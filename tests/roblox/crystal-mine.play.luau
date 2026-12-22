local players = game:GetService("Players")
local remote = game:GetService("ReplicatedStorage").Profile
print(#workspace:GetChildren(), "rocks")

-- Ann comes back, with a pickaxe that broke in an update and nearly enough for the next.
saved.Profiles = { player_1 = { coins = 45, pickaxe = 0, gems = { "Ruby" } } }
local ann = join("Ann", 1)
state[players].props.LocalPlayer = ann
local gui = instance("PlayerGui")
gui.Parent = ann
task.spawn(function()
	--[[client]]
end)

local screen = nil
local function look()
	screen = screen or gui:FindFirstChild("Mine")
	for _, child in screen:GetChildren() do
		print("  |", child.Text)
	end
	print("  | leaderstats:", ann.leaderstats.Coins.Value)
end
local function press(n)
	fire(screen:GetChildren()[n], "Activated", nil, 1)
end
-- Clicks rocks until so many have broken.
local function mine(player, count)
	while count > 0 do
		local rock = workspace:GetChildren()[1]
		if not rock then
			step(5)
			continue
		end
		local before = rock.Size
		fire(rock.ClickDetector, "MouseClick", player)
		if not rock.Parent then
			count -= 1
		elseif rock.Size == before then
			return print("the rock doesn't get smaller")
		end
	end
end

print("-- before her data has loaded")
mine(ann, 1)
print(show(invoke(game:GetService("ReplicatedStorage").Shop, ann, "Sell")))
step(1)
look()

print("-- mining, selling, upgrading")
mine(ann, 1)
look()
press(2)
look()
press(3)
look()
press(3)
press(3)
look()

print("-- a full bag")
mine(ann, 30)
look()
press(2)
press(2)
look()

print("-- the rocks grow back")
step(6)
print(#workspace:GetChildren(), "rocks")

print("-- a client that lies")
print(pcall(invoke, game:GetService("ReplicatedStorage").Shop, ann, "Free coins"))

print("-- data that can't be loaded isn't saved over")
does.Player = {
	Kick = function(self, message)
		print(`{self} is out: {message}`)
		fire(players, "PlayerRemoving", self)
		self.Parent = nil
	end,
}
FAIL_SAVES = true
join("Bob", 2)
step(10)
FAIL_SAVES = false
saved.Profiles.player_3 = { coins = "many", pickaxe = 0, gems = {} }
join("Cid", 3)
step(10)
print(show(saved.Profiles.player_2), show(saved.Profiles.player_3))

print("-- leaving during the autosave")
for id = 4, 8 do
	join(`P{id}`, id)
end
step(1)
local all = players:GetPlayers()
local writes = {}
local set = does.GlobalDataStore.SetAsync
does.GlobalDataStore.SetAsync = function(self, key, value)
	table.insert(writes, `{key}: {value.coins}`)
	return set(self, key, value)
end
while #writes == 0 do
	step(0.01)
end
-- Everyone who is still waiting for their turn earns something and leaves.
local later_writes = {}
for _, player in all do
	if writes[1] ~= `player_{player.UserId}: {player.leaderstats.Coins.Value}` then
		mine(player, 1)
		invoke(game:GetService("ReplicatedStorage").Shop, player, "Sell")
		later_writes[`player_{player.UserId}`] = player.leaderstats.Coins.Value
		player.Parent = nil
		fire(players, "PlayerRemoving", player)
	end
end
step(5)
for key, coins in later_writes do
	assert(saved.Profiles[key].coins == coins, `{key} lost progress`)
end
print("nobody lost anything")

print("-- the server stops")
writes = {}
close()
print(#writes, "saved")
coroutine.yield()
