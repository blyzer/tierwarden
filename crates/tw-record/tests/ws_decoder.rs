//! Passive WebSocket decoder (D05 §9.5): masking, lengths, fragments, control frames, permessage-deflate.

use tw_record::ws::{
    DecodeError, Decoder, Deflate, Deflater, Direction, Message, encode_frame, opcode,
};

const MASK: Option<[u8; 4]> = Some([0x37, 0xfa, 0x21, 0x3d]);

fn msg(code: u8, payload: &[u8]) -> Message {
    Message {
        opcode: code,
        payload: payload.to_vec(),
    }
}

#[test]
fn masked_client_frames_and_plain_server_frames_decode() {
    let mut c2s = Decoder::new(Direction::ClientToServer, None);
    let frame = encode_frame(true, false, opcode::TEXT, MASK, b"Hello");
    assert_ne!(&frame[6..], b"Hello", "payload is masked on the wire");
    assert_eq!(c2s.push(&frame).unwrap(), vec![msg(opcode::TEXT, b"Hello")]);

    let mut s2c = Decoder::new(Direction::ServerToClient, None);
    assert_eq!(
        s2c.push(&encode_frame(
            true,
            false,
            opcode::BINARY,
            None,
            &[0, 1, 255]
        ))
        .unwrap(),
        vec![msg(opcode::BINARY, &[0, 1, 255])]
    );
}

#[test]
fn wrong_masking_for_the_direction_fails() {
    let mut s2c = Decoder::new(Direction::ServerToClient, None);
    assert_eq!(
        s2c.push(&encode_frame(true, false, opcode::TEXT, MASK, b"x")),
        Err(DecodeError::Masking)
    );
    assert_eq!(
        s2c.push(b"anything"),
        Err(DecodeError::Failed),
        "a failed decoder stays failed"
    );
}

#[test]
fn extended_lengths_decode_even_fed_byte_by_byte() {
    for len in [125usize, 126, 65_535, 65_536, 200_000] {
        let payload: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let frame = encode_frame(true, false, opcode::BINARY, MASK, &payload);
        let mut decoder = Decoder::new(Direction::ClientToServer, None);
        let mut out = Vec::new();
        if len <= 65_536 {
            for byte in &frame {
                out.extend(decoder.push(std::slice::from_ref(byte)).unwrap());
            }
        } else {
            for piece in frame.chunks(4093) {
                out.extend(decoder.push(piece).unwrap());
            }
        }
        assert_eq!(out, vec![msg(opcode::BINARY, &payload)], "len {len}");
        assert!(decoder.is_idle());
    }
}

#[test]
fn fragments_reassemble_with_interleaved_control_frames() {
    let mut wire = encode_frame(false, false, opcode::TEXT, None, b"{\"type\":");
    wire.extend(encode_frame(true, false, opcode::PING, None, b"p"));
    wire.extend(encode_frame(
        false,
        false,
        opcode::CONTINUATION,
        None,
        b"\"response.",
    ));
    wire.extend(encode_frame(
        true,
        false,
        opcode::CONTINUATION,
        None,
        b"done\"}",
    ));
    wire.extend(encode_frame(
        true,
        false,
        opcode::CLOSE,
        None,
        &[0x03, 0xe8, b'o', b'k'],
    ));
    let mut decoder = Decoder::new(Direction::ServerToClient, None);
    assert_eq!(
        decoder.push(&wire).unwrap(),
        vec![
            msg(opcode::PING, b"p"),
            msg(opcode::TEXT, b"{\"type\":\"response.done\"}"),
            msg(opcode::CLOSE, &[0x03, 0xe8, b'o', b'k']),
        ]
    );
}

#[test]
fn protocol_errors_stop_the_decoder() {
    let cases: Vec<(Vec<u8>, DecodeError)> = vec![
        (
            encode_frame(true, false, opcode::CONTINUATION, None, b"x"),
            DecodeError::UnexpectedContinuation,
        ),
        (
            [
                encode_frame(false, false, opcode::TEXT, None, b"a"),
                encode_frame(true, false, opcode::TEXT, None, b"b"),
            ]
            .concat(),
            DecodeError::UnfinishedMessage,
        ),
        (
            encode_frame(false, false, opcode::PING, None, b"x"),
            DecodeError::ControlFrame,
        ),
        (
            encode_frame(true, true, opcode::TEXT, None, b"x"),
            DecodeError::ReservedBits,
        ),
        (
            encode_frame(true, false, 0x3, None, b"x"),
            DecodeError::ReservedOpcode(0x3),
        ),
    ];
    for (wire, expected) in cases {
        let mut decoder = Decoder::new(Direction::ServerToClient, None);
        assert_eq!(decoder.push(&wire), Err(expected));
    }
    let mut small = Decoder::new(Direction::ServerToClient, None).with_max_message(4);
    assert_eq!(
        small.push(&encode_frame(true, false, opcode::TEXT, None, b"12345")),
        Err(DecodeError::TooLarge(4))
    );
}

#[test]
fn negotiation_is_parsed_from_the_101() {
    assert_eq!(
        Deflate::negotiated("permessage-deflate"),
        Some(Deflate::default())
    );
    assert_eq!(
        Deflate::negotiated(
            "permessage-deflate; server_no_context_takeover; client_max_window_bits=15"
        ),
        Some(Deflate {
            server_no_context_takeover: true,
            client_no_context_takeover: false
        })
    );
    assert_eq!(Deflate::negotiated("x-webkit-deflate-frame"), None);
}

/// Second message reuses the first's dictionary: only decodable with one inflate state kept across messages.
#[test]
fn deflate_with_context_takeover_keeps_one_state_per_direction() {
    let deflate = Deflate::default();
    let mut sender = Deflater::new(false);
    let text =
        b"{\"type\":\"response.output_text.delta\",\"delta\":\"repeated phrase repeated phrase\"}";
    let first = sender.compress(text);
    let second = sender.compress(text);
    assert!(
        second.len() < first.len(),
        "second message must lean on the shared window"
    );

    let mut wire = encode_frame(true, true, opcode::TEXT, None, &first);
    wire.extend(encode_frame(true, true, opcode::TEXT, None, &second));
    let mut decoder = Decoder::new(Direction::ServerToClient, Some(deflate));
    assert_eq!(
        decoder.push(&wire).unwrap(),
        vec![msg(opcode::TEXT, text), msg(opcode::TEXT, text)]
    );

    // Without the shared state (fresh decoder) the second message cannot be inflated correctly.
    let mut fresh = Decoder::new(Direction::ServerToClient, Some(deflate));
    let decoded = fresh.push(&encode_frame(true, true, opcode::TEXT, None, &second));
    assert!(
        decoded
            .map(|m| m != vec![msg(opcode::TEXT, text)])
            .unwrap_or(true)
    );
}

#[test]
fn deflate_no_context_takeover_resets_after_each_message() {
    let deflate = Deflate {
        client_no_context_takeover: true,
        server_no_context_takeover: false,
    };
    let mut sender = Deflater::new(true);
    let mut decoder = Decoder::new(Direction::ClientToServer, Some(deflate));
    for text in [
        &b"response.create one"[..],
        b"response.create two",
        b"response.create two",
    ] {
        let frame = encode_frame(true, true, opcode::TEXT, MASK, &sender.compress(text));
        assert_eq!(decoder.push(&frame).unwrap(), vec![msg(opcode::TEXT, text)]);
    }
}

#[test]
fn compressed_message_split_over_fragments_inflates_once_complete() {
    let mut sender = Deflater::new(false);
    let text: Vec<u8> = b"chunk-".iter().copied().cycle().take(50_000).collect();
    let compressed = sender.compress(&text);
    let (a, b) = compressed.split_at(compressed.len() / 2);
    let mut wire = encode_frame(false, true, opcode::BINARY, MASK, a);
    wire.extend(encode_frame(true, false, opcode::PONG, MASK, b""));
    wire.extend(encode_frame(true, false, opcode::CONTINUATION, MASK, b));
    let mut decoder = Decoder::new(Direction::ClientToServer, Some(Deflate::default()));
    assert_eq!(
        decoder.push(&wire).unwrap(),
        vec![msg(opcode::PONG, b""), msg(opcode::BINARY, &text)]
    );
}
