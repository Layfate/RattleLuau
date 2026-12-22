//! Shows the player's coins at the top of the screen.

use roblox::*;
use shared::{Message, REMOTE};

fn main() {
    let player = Players::service().local_player();
    let screen = ScreenGui::new();
    screen.set_name("Coins");
    screen.set_reset_on_spawn(false);

    let label = TextLabel::new();
    label.set_size(UDim2::from_offset(260, 50));
    label.set_position(UDim2::new(0.5, -130, 0.0, 10));
    label.set_text_size(28.0);
    label.set_text("Find the coins!");
    label.set_parent(&screen);
    screen.set_parent(&player.wait_for::<PlayerGui>("PlayerGui"));

    let remote = ReplicatedStorage::service().wait_for::<RemoteEvent>(REMOTE);
    remote.on_client_event(move |message: Message| match message {
        Message::Coins(1) => label.set_text("1 coin"),
        Message::Coins(n) => label.set_text(&format!("{n} coins")),
        Message::AllFound { seconds } => label.set_text(&format!("All found in {seconds:.1} s")),
    });
}
