local prices = instance("ModuleScript")
prices.Name = "Prices"
prices.Parent = game:GetService("ServerStorage")
modules[prices] = {
	price = function(name, count)
		if not count then
			error("no price")
		end
		return 7 * count
	end,
	version = 3,
}
step(0.1)
local ann = join("Ann", 1)
local bob = join("Bob", 2)
print(ann:GetAttribute("Team"), bob:GetAttribute("Team"), ann:GetAttribute("Joined"))
local ask = game:GetService("ReplicatedStorage").Hit
local function as(player, ...)
	print(show(invoke(ask, player, ...)))
end
as(ann, 1, 3)
as(bob, 0, 50)
as(bob, 7, 50)
as(join("Late", 3), 0, 20)
print(pcall(invoke, ask, bob, "1", 2))
print(pcall(invoke, ask, bob, 1))
