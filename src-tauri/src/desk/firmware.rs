//! The Sovereign Gate firmware that comes with the app (build.rs): boards with an older one get it
//! when they connect, over USB or Wi-Fi (`Link::update_firmware`, the board's ota.rs).

/// The image built into the app (empty when the app was built without one).
const IMAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sovereign-gate.bin"));

/// The firmware's version, if the app has one.
pub fn version() -> Option<String> {
    desk_link::firmware::version(IMAGE)
}

/// The image, if a board with `board_version` should get it.
pub fn for_board(board_version: &str) -> Option<&'static [u8]> {
    version().filter(|v| desk_link::firmware::newer(v, board_version)).map(|_| IMAGE)
}
