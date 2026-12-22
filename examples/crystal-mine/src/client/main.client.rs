//! Shows what the player owns, with buttons to sell and to upgrade.

use roblox::*;
use shared::{BAG, PROFILE, Profile, Reply, Request, SHOP};

fn style(object: &GuiObject, position: UDim2, color: Color3) {
    object.set_size(UDim2::from_offset(240, 44));
    object.set_position(position);
    object.set_background_color3(color);
    let corner = UICorner::new();
    corner.set_corner_radius(UDim::new(0.0, 10));
    corner.set_parent(object);
}

/// A button that sends a request, and shows the answer in `status`.
fn button(screen: &ScreenGui, y: i32, color: Color3, request: Request, shop: RemoteFunction, status: TextLabel) -> TextButton {
    let button = TextButton::new();
    style(&button, UDim2::from_offset(16, y), color);
    button.set_text_color3(Color3::new(1.0, 1.0, 1.0));
    button.set_text_size(20.0);
    button.set_parent(screen);
    button.activated().connect(move |_, _| {
        let text = match shop.invoke_server::<Request, Reply>(request) {
            Ok(Reply::Sold { earned: 0 }) => "You have nothing to sell".to_string(),
            Ok(Reply::Sold { earned }) => format!("Sold for {earned} coins"),
            Ok(Reply::Upgraded { pickaxe }) => format!("{pickaxe} pickaxe!"),
            Ok(Reply::Refused(why)) => why.to_string(),
            Err(_) => "The shop didn't answer".to_string(),
        };
        status.set_text(&text);
    });
    button
}

fn main() {
    let storage = ReplicatedStorage::service();
    let remote = storage.wait_for::<RemoteEvent>(PROFILE);
    let shop = storage.wait_for::<RemoteFunction>(SHOP);

    let screen = ScreenGui::new();
    screen.set_name("Mine");
    screen.set_reset_on_spawn(false);
    let status = TextLabel::new();
    style(&status, UDim2::from_offset(16, 80), Color3::from_rgb(35, 35, 45));
    status.set_text_color3(Color3::new(1.0, 1.0, 1.0));
    status.set_text_size(18.0);
    status.set_text("Click a rock to mine it");
    status.set_parent(&screen);
    let sell = button(&screen, 132, Color3::from_rgb(40, 140, 90), Request::Sell, shop, status);
    let upgrade = button(&screen, 184, Color3::from_rgb(60, 100, 200), Request::Upgrade, shop, status);

    remote.on_client_event(move |profile: Profile| {
        let worth: i64 = profile.gems.iter().map(|gem| gem.price()).sum();
        sell.set_text(&format!("Sell {}/{BAG} gems: {worth}", profile.gems.len()));
        upgrade.set_text(&match profile.next_pickaxe() {
            Some(next) => format!("{} pickaxe: {}", next.name, next.price),
            None => format!("{} pickaxe", profile.pickaxe().name),
        });
        if profile.bag_is_full() {
            status.set_text("Your bag is full: sell your gems");
        }
    });
    screen.set_parent(&Players::service().local_player().wait_for::<PlayerGui>("PlayerGui"));
}
