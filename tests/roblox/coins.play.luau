local shop = instance("RemoteEvent")
shop.Name = "Shop"
shop.Parent = game:GetService("ReplicatedStorage")

saved.Saves = {
	player_2 = { coins = 40, items = { { tag = "Sword", damage = 7 } }, best = { level1 = 9.5 }, title = "Sir" },
	player_3 = { coins = "lots", items = {}, best = {} },
}
local ann = join("Ann", 1)
local bob = join("Bob", 2)
local cid = join("Cid", 3)
step(1)
for _, player in { ann, bob, cid } do
	print(player.Name, "has", player.leaderstats.Coins.Value)
end

print("-- Ann touches a coin twice, and a wall touches another")
ann.Character = instance("Model")
local foot = instance("Part")
foot.Parent = ann.Character
local coin = workspace:FindFirstChildOfClass("Part")
print(coin.CFrame.Position, coin.Material, coin.Color)
fire(coin, "Touched", foot)
print("coin's parent:", coin.Parent)
local next_coin = workspace:FindFirstChildOfClass("Part")
fire(next_coin, "Touched", instance("Part"))
print("Ann has", ann.leaderstats.Coins.Value, "and the next coin is in", next_coin.Parent)

print("-- the shop")
fire(shop, "OnServerEvent", ann, { tag = "Buy", _0 = 3 })
fire(shop, "OnServerEvent", ann, { tag = "Buy", _0 = -3 })
fire(shop, "OnServerEvent", bob, { tag = "Sell", slot = 2 })
fire(shop, "OnServerEvent", bob, { tag = "Leave" })
fire(shop, "OnServerEvent", cid, { tag = "Buy", _0 = "3" })
fire(shop, "OnServerEvent", cid, { tag = "Buy", _0 = 1.5 })
fire(shop, "OnServerEvent", cid, { tag = "Sell" })
fire(shop, "OnServerEvent", cid, { tag = "Hack" })
fire(shop, "OnServerEvent", cid, 5)
fire(shop, "OnServerEvent", cid)

print("-- they leave")
fire(game:GetService("Players"), "PlayerRemoving", ann)
fire(game:GetService("Players"), "PlayerRemoving", bob)
step(1)
print(show(saved.Saves))
FAIL_SAVES = true
fire(game:GetService("Players"), "PlayerRemoving", cid)
join("Dee", 4)
step(1)
fire(game:GetService("RunService"), "Heartbeat", 0.5)
print("a coin turned:", workspace:FindFirstChildOfClass("Part").CFrame.LookVector)
