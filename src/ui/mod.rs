pub mod channel_page;
pub mod details_sheet;
pub mod icons;
pub mod image_loader;
pub mod player_card;
pub mod rail;
pub mod video_card;
pub mod window;

#[cfg(all(feature = "embedded-player", target_os = "linux"))]
pub mod embedded_player;

#[cfg(all(feature = "embedded-player", target_os = "linux"))]
mod shorts_playback;

#[cfg(all(feature = "embedded-player", target_os = "linux"))]
mod shorts_view;
