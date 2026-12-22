-- A stand-in for Roblox, for tests. It knows every member that Roblox's API
-- dump lists, and fails on a name, an argument or a type that doesn't fit.
-- What calls do is only written for the few that the tests need.

local real_type = type
local kind_of = setmetatable({}, { __mode = "k" })
function typeof(x)
	return kind_of[x] or real_type(x)
end

-- Classes and enums

local classes, item_of = {}, {}
Enum = {}

local function split(text)
	return string.split(text, " ")
end

do
	local class
	for _, line in string.split(API, "\n") do
		local p = split(line)
		if p[1] == "C" then
			class = { name = p[2], super = p[3], flags = p[4], members = {} }
			classes[p[2]] = class
		elseif p[1] == "N" then
			local enum = {}
			kind_of[enum] = "Enum"
			setmetatable(enum, {
				__tostring = function()
					return p[2]
				end,
				__index = function(_, key)
					error(`{key} is not a valid member of "Enum.{p[2]}"`, 2)
				end,
			})
			Enum[p[2]] = enum
			for i = 3, if p[3] == "" then 2 else #p do
				local name, value = p[i]:match("(.+)=(.+)")
				local item = setmetatable({ Name = name, Value = tonumber(value), EnumType = enum }, {
					__tostring = function()
						return `Enum.{p[2]}.{name}`
					end,
				})
				kind_of[item] = "EnumItem"
				rawset(enum, name, item)
				item_of[p[2]] = item_of[p[2]] or item
			end
		elseif #p > 1 then
			class.members[p[2]] = { kind = p[1], name = p[2], class = class.name, parts = p }
		end
	end
end

local function is_a(class, of)
	while classes[class] do
		if class == of then
			return true
		end
		class = classes[class].super
	end
	return of == "Object"
end

local function member(class, key)
	while classes[class] do
		if classes[class].members[key] then
			return classes[class].members[key]
		end
		class = classes[class].super
	end
	return nil
end

-- The dump doesn't say that this one can be left out.
classes.Instance.members.WaitForChild.parts[5] ..= "?"

-- Roblox's own types

local make = {}

-- A type whose values can't change, and that are equal if their parts are.
local function datatype(name, fields, ops)
	local meta = ops or {}
	local methods = meta.methods or {}
	meta.__index = function(self, key)
		local part = rawget(self, "parts")[key]
		if part ~= nil then
			return part
		end
		local get = meta.get and meta.get[key]
		if get then
			return get(self)
		end
		return methods[key] or error(`{key} is not a valid member of {name}`, 2)
	end
	meta.__newindex = function(_, key)
		error(`{key} cannot be assigned to`, 2)
	end
	meta.__eq = function(a, b)
		for _, field in fields do
			if a[field] ~= b[field] then
				return false
			end
		end
		return true
	end
	meta.__tostring = meta.show or function(self)
		local out = {}
		for _, field in fields do
			table.insert(out, tostring(self[field]))
		end
		return table.concat(out, ", ")
	end
	make[name] = function(...)
		local parts = {}
		for i, field in fields do
			parts[field] = (select(i, ...))
		end
		local self = setmetatable({ parts = parts }, meta)
		kind_of[self] = name
		return self
	end
	return make[name]
end

local function want(x, name, what)
	if typeof(x) ~= name then
		error(`{what}: expected {name}, got {typeof(x)}`, 3)
	end
	return x
end

local function numbers(what, ...)
	for i = 1, select("#", ...) do
		want((select(i, ...)), "number", what)
	end
	return ...
end

local v3
local function each(a, b, f)
	local function part(v, k)
		return if real_type(v) == "number" then v else want(v, "Vector3", "Vector3 arithmetic")[k]
	end
	return v3(f(part(a, "X"), part(b, "X")), f(part(a, "Y"), part(b, "Y")), f(part(a, "Z"), part(b, "Z")))
end
v3 = datatype("Vector3", { "X", "Y", "Z" }, {
	__add = function(a, b)
		want(a, "Vector3", "+")
		want(b, "Vector3", "+")
		return each(a, b, function(x, y)
			return x + y
		end)
	end,
	__sub = function(a, b)
		want(a, "Vector3", "-")
		want(b, "Vector3", "-")
		return each(a, b, function(x, y)
			return x - y
		end)
	end,
	__mul = function(a, b)
		return each(a, b, function(x, y)
			return x * y
		end)
	end,
	__div = function(a, b)
		return each(a, b, function(x, y)
			return x / y
		end)
	end,
	__unm = function(a)
		return v3(-a.X, -a.Y, -a.Z)
	end,
	get = {
		Magnitude = function(a)
			return math.sqrt(a:Dot(a))
		end,
		Unit = function(a)
			return a / a.Magnitude
		end,
	},
	methods = {
		Dot = function(a, b)
			return a.X * b.X + a.Y * b.Y + a.Z * b.Z
		end,
		Cross = function(a, b)
			return v3(a.Y * b.Z - a.Z * b.Y, a.Z * b.X - a.X * b.Z, a.X * b.Y - a.Y * b.X)
		end,
		Lerp = function(a, b, t)
			return a + (b - a) * t
		end,
	},
})
Vector3 = {
	new = function(x, y, z)
		return v3(numbers("Vector3.new", x or 0, y or 0, z or 0))
	end,
	zero = v3(0, 0, 0),
	one = v3(1, 1, 1),
	xAxis = v3(1, 0, 0),
	yAxis = v3(0, 1, 0),
	zAxis = v3(0, 0, 1),
}

local v2 = datatype("Vector2", { "X", "Y" }, {
	__add = function(a, b)
		return Vector2.new(a.X + b.X, a.Y + b.Y)
	end,
	__sub = function(a, b)
		return Vector2.new(a.X - b.X, a.Y - b.Y)
	end,
	__mul = function(a, b)
		return Vector2.new(a.X * b, a.Y * b)
	end,
	get = {
		Magnitude = function(a)
			return math.sqrt(a.X * a.X + a.Y * a.Y)
		end,
	},
})
Vector2 = {
	new = function(x, y)
		return v2(numbers("Vector2.new", x, y))
	end,
	zero = v2(0, 0),
	one = v2(1, 1),
}

-- `Right`, `Up` and `Back` are the columns of the rotation.
local cf
local function turn(c, v)
	return c.Right * v.X + c.Up * v.Y + c.Back * v.Z
end
cf = datatype("CFrame", { "Position", "Right", "Up", "Back" }, {
	__mul = function(a, b)
		if typeof(b) == "Vector3" then
			return a.Position + turn(a, b)
		end
		want(b, "CFrame", "CFrame *")
		return cf(a * b.Position, turn(a, b.Right), turn(a, b.Up), turn(a, b.Back))
	end,
	__add = function(a, b)
		return cf(a.Position + b, a.Right, a.Up, a.Back)
	end,
	__sub = function(a, b)
		return cf(a.Position - b, a.Right, a.Up, a.Back)
	end,
	get = {
		X = function(c)
			return c.Position.X
		end,
		Y = function(c)
			return c.Position.Y
		end,
		Z = function(c)
			return c.Position.Z
		end,
		LookVector = function(c)
			return -c.Back
		end,
		RightVector = function(c)
			return c.Right
		end,
		UpVector = function(c)
			return c.Up
		end,
		Rotation = function(c)
			return cf(Vector3.zero, c.Right, c.Up, c.Back)
		end,
	},
})
local function at(position)
	return cf(position, Vector3.xAxis, Vector3.yAxis, Vector3.zAxis)
end
CFrame = {
	new = function(x, y, z)
		return at(if typeof(x) == "Vector3" then x else Vector3.new(x, y, z))
	end,
	identity = at(Vector3.zero),
	Angles = function(x, y, z)
		numbers("CFrame.Angles", x, y, z)
		local function around(right, up, back)
			return cf(Vector3.zero, right, up, back)
		end
		local cx, sx, cy, sy, cz, sz = math.cos(x), math.sin(x), math.cos(y), math.sin(y), math.cos(z), math.sin(z)
		return around(Vector3.xAxis, v3(0, cx, sx), v3(0, -sx, cx))
			* around(v3(cy, 0, -sy), Vector3.yAxis, v3(sy, 0, cy))
			* around(v3(cz, sz, 0), v3(-sz, cz, 0), Vector3.zAxis)
	end,
	lookAt = function(from, to)
		local back = -(to - from).Unit
		local right = Vector3.yAxis:Cross(back).Unit
		return cf(from, right, back:Cross(right), back)
	end,
}

local color = datatype("Color3", { "R", "G", "B" })
Color3 = {
	new = function(r, g, b)
		return color(numbers("Color3.new", r, g, b))
	end,
	fromRGB = function(r, g, b)
		numbers("Color3.fromRGB", r, g, b)
		return color(r / 255, g / 255, b / 255)
	end,
}

local udim = datatype("UDim", { "Scale", "Offset" })
UDim = {
	new = function(scale, offset)
		return udim(numbers("UDim.new", scale, offset))
	end,
}
local udim2 = datatype("UDim2", { "X", "Y" }, {
	show = function(self)
		return `\{{self.X}}, \{{self.Y}}`
	end,
})
UDim2 = {
	new = function(a, b, c, d)
		numbers("UDim2.new", a, b, c, d)
		return udim2(udim(a, b), udim(c, d))
	end,
	fromScale = function(x, y)
		return UDim2.new(x, 0, y, 0)
	end,
	fromOffset = function(x, y)
		return UDim2.new(0, x, 0, y)
	end,
}

-- Types that the tests only pass around.
local function plain(name, fields, make_with, kinds)
	local new = datatype(name, fields)
	return {
		[make_with or "new"] = function(...)
			local args = table.pack(...)
			for i, kind in kinds or {} do
				if args[i] ~= nil or not kind:find("?", 1, true) then
					want(args[i], (kind:gsub("?", "")), name)
				end
			end
			return new(...)
		end,
	}
end
NumberRange = plain("NumberRange", { "Min", "Max" }, "new", { "number", "number" })
NumberSequence = plain("NumberSequence", { "From", "To" })
ColorSequence = plain("ColorSequence", { "From", "To" })
Rect = plain("Rect", { "Min", "Max" }, "new", { "Vector2", "Vector2" })
Ray = plain("Ray", { "Origin", "Direction" }, "new", { "Vector3", "Vector3" })
Region3 = plain("Region3", { "Min", "Max" }, "new", { "Vector3", "Vector3" })
Vector3int16 = plain("Vector3int16", { "X", "Y", "Z" }, "new", { "number", "number", "number" })
Region3int16 = plain("Region3int16", { "Min", "Max" }, "new", { "Vector3int16", "Vector3int16" })
BrickColor = plain("BrickColor", { "Name" })
PhysicalProperties = plain("PhysicalProperties", { "Density", "Friction", "Elasticity" })
Font = plain("Font", { "Family" }, "fromEnum", { "EnumItem" })
Content = plain("Content", { "Uri" }, "fromUri", { "string" })
DateTime = plain("DateTime", { "UnixTimestamp" }, "fromUnixTimestamp", { "number" })
TweenInfo = plain("TweenInfo", { "Time", "EasingStyle", "EasingDirection", "RepeatCount", "Reverses", "DelayTime" },
	"new", { "number", "EnumItem?", "EnumItem?", "number?", "boolean?", "number?" })
Faces = plain("Faces", {})
Axes = plain("Axes", {})

local function settings(name)
	return {
		new = function()
			local self = {}
			kind_of[self] = name
			return self
		end,
	}
end
RaycastParams = settings("RaycastParams")
OverlapParams = settings("OverlapParams")

Random = {
	new = function(seed)
		local state = seed or 1
		local self = {}
		kind_of[self] = "Random"
		function self:NextNumber(low, high)
			state = (state * 16807 + 11) % 2147483647
			local x = state / 2147483647
			return if low then low + (high - low) * x else x
		end
		function self:NextInteger(low, high)
			return math.floor(self:NextNumber() * (high - low + 1)) + low
		end
		return self
	end,
}

-- Time, which only passes when everything waits

local now, queue, order = 0, {}, 0
local os = setmetatable({
	clock = function()
		return now
	end,
}, { __index = os })
local function later(seconds, thread, ...)
	order += 1
	table.insert(queue, { at = now + seconds, order = order, thread = thread, args = table.pack(...) })
	return thread
end
local function run(thread, ...)
	local ok, why = coroutine.resume(thread, ...)
	if not ok then
		print(`error: {(tostring(why):gsub("^.-:%d+: ", ""))}`)
	end
	return thread
end
local function as_thread(f)
	return if real_type(f) == "thread" then f else coroutine.create(want(f, "function", "task"))
end
task = {
	wait = function(seconds)
		want(seconds, "number", "task.wait")
		later(seconds, coroutine.running())
		return coroutine.yield()
	end,
	spawn = function(f, ...)
		return run(as_thread(f), ...)
	end,
	defer = function(f, ...)
		return later(0, as_thread(f), ...)
	end,
	delay = function(seconds, f, ...)
		want(seconds, "number", "task.delay")
		return later(seconds, as_thread(f), ...)
	end,
	cancel = function(thread)
		for i, item in queue do
			if item.thread == thread then
				table.remove(queue, i)
				return
			end
		end
		coroutine.close(thread)
	end,
}
function warn(...)
	print("warning:", ...)
end

-- Events

local function signal(name)
	local self, handlers = {}, {}
	kind_of[self] = "RBXScriptSignal"
	function self:Connect(f)
		assert(self and kind_of[self] == "RBXScriptSignal", `use ':' to call {name}:Connect`)
		want(f, "function", `{name}:Connect`)
		local connection = { Connected = true }
		kind_of[connection] = "RBXScriptConnection"
		function connection:Disconnect()
			connection.Connected = false
			handlers[connection] = nil
		end
		handlers[connection] = f
		table.insert(handlers, connection)
		return connection
	end
	function self:Once(f)
		local connection
		connection = self:Connect(function(...)
			connection:Disconnect()
			f(...)
		end)
		return connection
	end
	function self:Wait()
		local thread = coroutine.running()
		self:Once(function(...)
			task.spawn(thread, ...)
		end)
		return coroutine.yield()
	end
	local function fire(...)
		for _, connection in table.clone(handlers) do
			local f = if real_type(connection) == "table" then handlers[connection] else nil
			if f then
				task.spawn(f, ...)
			end
		end
	end
	return self, fire
end

-- Checking values

local function shown(x)
	return if typeof(x) == "Instance" then x.ClassName else typeof(x)
end

local TYPES = {
	bool = "boolean", string = "string", int = "number", int64 = "number", float = "number", double = "number",
	ContentId = "string", CoordinateFrame = "CFrame", OptionalCoordinateFrame = "CFrame", Function = "function",
	Array = "table", Dictionary = "table", Map = "table", Instances = "table", User = "number",
}

local function fits(t, x)
	local category, name = t:match("(.):([%w_]+)")
	if name == "Variant" or name == "Tuple" then
		return true
	elseif category == "c" then
		return x == nil or (typeof(x) == "Instance" and is_a(x.ClassName, name))
	elseif category == "e" then
		return typeof(x) == "EnumItem" and x.EnumType == Enum[name]
	elseif name == "int" or name == "int64" then
		return typeof(x) == "number" and x % 1 == 0
	elseif name == "PhysicalProperties" or name == "OptionalCoordinateFrame" then
		return x == nil or typeof(x) == (TYPES[name] or name)
	end
	return typeof(x) == (TYPES[name] or name)
end

local function check(where, t, x)
	if not fits(t, x) then
		error(`{where}: expected {t:sub(3)}, got {shown(x)}`, 0)
	end
end

local defaults = {
	Vector3 = Vector3.zero, Vector2 = Vector2.zero, CFrame = CFrame.identity, CoordinateFrame = CFrame.identity,
	Color3 = Color3.new(0, 0, 0), UDim = UDim.new(0, 0), UDim2 = UDim2.new(0, 0, 0, 0),
	NumberRange = NumberRange.new(0, 0), Rect = Rect.new(Vector2.zero, Vector2.zero),
	NumberSequence = NumberSequence.new(0), ColorSequence = ColorSequence.new(0), BrickColor = BrickColor.new("Grey"),
	Font = Font.fromEnum(Enum.Font.Arial), Content = Content.fromUri(""), Faces = Faces.new(), Axes = Axes.new(),
	Ray = Ray.new(Vector3.zero, Vector3.zero), Region3 = Region3.new(Vector3.zero, Vector3.zero),
	DateTime = DateTime.fromUnixTimestamp(0),
}
local instance

local function default(t)
	local category, name = t:match("(.):([%w_]+)")
	if name == "PartType" then
		return Enum.PartType.Block
	elseif category == "e" then
		return item_of[name]
	elseif TYPES[name] == "boolean" then
		return false
	elseif TYPES[name] == "number" then
		return 0
	elseif TYPES[name] == "string" then
		return ""
	elseif TYPES[name] == "table" then
		return {}
	end
	return defaults[name]
end

-- What gets through a remote: a copy, or an error where Roblox would lose something.
local function send(x, as_json)
	local kind = typeof(x)
	if kind == "function" or kind == "thread" or kind:find("RBXScript") or (as_json and kind_of[x]) then
		error(`a {kind} can't be sent`, 0)
	end
	if kind ~= "table" then
		return x
	end
	local out, named, listed = {}, 0, 0
	for key, value in x do
		if real_type(key) == "number" then
			listed += 1
		elseif real_type(key) == "string" then
			named += 1
		else
			error(`a table with a {typeof(key)} as a key can't be sent`, 0)
		end
		out[key] = send(value, as_json)
	end
	if named > 0 and listed > 0 then
		error("a table with both a list and names loses one of them", 0)
	end
	if listed ~= #x then
		error("a list with gaps is cut short", 0)
	end
	return out
end

local function send_all(...)
	local all = table.pack(...)
	for i = 1, all.n do
		all[i] = send(all[i])
	end
	return table.unpack(all, 1, all.n)
end

-- Instances

local state = setmetatable({}, { __mode = "k" })
local does, fire_of, services = {}, {}, {}

local function event(self, name)
	local s = state[self]
	if not s.signals[name] then
		s.signals[name], s.fires[name] = signal(name)
	end
	return s.signals[name]
end

-- Makes an event happen, from a test.
function fire(self, name, ...)
	local info = member(self.ClassName, name)
	assert(info and info.kind == "E", `{self.ClassName} has no event {name}`)
	event(self, name)
	state[self].fires[name](...)
end

local function set_parent(self, parent)
	local s = state[self]
	if s.props.Parent then
		local all = state[s.props.Parent].children
		table.remove(all, table.find(all, self))
	end
	s.props.Parent = parent
	if parent then
		table.insert(state[parent].children, self)
		fire(parent, "ChildAdded", self)
	end
end

local meta = {}
function meta.__index(self, key)
	local s = state[self]
	local info = member(s.class, key)
	if not info then
		for _, child in s.children do
			if child.Name == key then
				return child
			end
		end
		error(`{key} is not a valid member of {s.class} "{s.props.Name}"`, 2)
	end
	if info.kind == "P" then
		local value = s.props[key]
		if value == nil then
			value = default(info.parts[3])
		end
		return value
	elseif info.kind == "E" then
		return event(self, key)
	elseif info.kind == "B" then
		error(`{key} is a callback member of {s.class}; you can only set the callback value`, 2)
	end
	return function(this, ...)
		assert(state[this] and is_a(this.ClassName, info.class), `use ':' to call {info.class}:{key}`)
		local args = table.pack(...)
		local params = #info.parts - 3
		if args.n > params and info.parts[3 + params] ~= "g:Tuple" then
			error(`{info.class}:{key} takes {params} arguments, but got {args.n}`, 0)
		end
		for i = 1, params do
			local t = info.parts[3 + i]
			if not (args[i] == nil and t:sub(-1) == "?") then
				check(`{info.class}:{key}, argument {i}`, t, args[i])
			end
		end
		local f = does[info.class] and does[info.class][key]
		if f then
			return f(this, ...)
		end
		local ret = info.parts[3]
		if ret:sub(1, 2) == "c:" and MAKE_RESULTS then
			return instance(ret:sub(3))
		end
		return default(ret)
	end
end
function meta.__newindex(self, key, value)
	local s = state[self]
	local info = member(s.class, key) or error(`{key} is not a valid member of {s.class}`, 2)
	if info.kind == "B" then
		s.props[key] = want(value, "function", `{s.class}.{key}`)
		return
	end
	if info.kind ~= "P" or info.parts[4] == "-r" then
		error(`{s.class}.{key} can't be set`, 2)
	end
	check(`{s.class}.{key}`, info.parts[3], value)
	if key == "Parent" then
		set_parent(self, value)
	elseif s.props[key] ~= value then
		s.props[key] = value
		if s.watched[key] then
			s.watched[key]()
		end
	end
end
function meta.__tostring(self)
	return self.Name
end

function instance(class)
	local self = {}
	state[self] = {
		class = class, children = {}, signals = {}, fires = {}, attributes = {}, watched = {}, watchers = {}, tags = {},
		props = { Name = class, ClassName = class },
	}
	kind_of[self] = "Instance"
	return setmetatable(self, meta)
end

Instance = {
	new = function(class, parent)
		if parent then
			error("the second argument of Instance.new is slow", 2)
		end
		if not classes[class] or classes[class].flags:find("n") then
			error(`Unable to create an Instance of type "{class}"`, 2)
		end
		return instance(class)
	end,
}

local function descendants(self, out)
	for _, child in state[self].children do
		table.insert(out, child)
		descendants(child, out)
	end
	return out
end

does.Object = {
	IsA = function(self, class)
		assert(classes[class], `{class} isn't a class`)
		return is_a(self.ClassName, class)
	end,
	GetPropertyChangedSignal = function(self, key)
		assert(member(self.ClassName, key), `{key} is not a valid property name.`)
		local s = state[self]
		if not s.watchers[key] then
			s.watchers[key], s.watched[key] = signal(key)
		end
		return s.watchers[key]
	end,
}
local function first(list, test)
	for _, x in list do
		if test(x) then
			return x
		end
	end
	return nil
end
does.Instance = {
	FindFirstChild = function(self, name, deep)
		return first(if deep then descendants(self, {}) else state[self].children, function(x)
			return x.Name == name
		end)
	end,
	FindFirstChildOfClass = function(self, class)
		return first(state[self].children, function(x)
			return x.ClassName == class
		end)
	end,
	FindFirstChildWhichIsA = function(self, class)
		return first(state[self].children, function(x)
			return x:IsA(class)
		end)
	end,
	FindFirstAncestorOfClass = function(self, class)
		local at = self.Parent
		while at and at.ClassName ~= class do
			at = at.Parent
		end
		return at
	end,
	WaitForChild = function(self, name, seconds)
		local any = name:match("^any (%w+)$")
		if any then
			return instance(any)
		end
		local ends = now + (seconds or 1000)
		while true do
			local child = self:FindFirstChild(name)
			if child or now >= ends then
				return child
			end
			task.wait(0.1)
		end
	end,
	GetChildren = function(self)
		return table.clone(state[self].children)
	end,
	GetDescendants = function(self)
		return descendants(self, {})
	end,
	GetFullName = function(self)
		return if self.Parent and self.Parent ~= game then `{self.Parent:GetFullName()}.{self.Name}` else self.Name
	end,
	Destroy = function(self)
		for _, child in table.clone(state[self].children) do
			child:Destroy()
		end
		set_parent(self, nil)
		state[self].signals, state[self].fires = {}, {}
	end,
	Clone = function(self)
		local copy = instance(self.ClassName)
		for key, value in state[self].props do
			if key ~= "Parent" then
				state[copy].props[key] = value
			end
		end
		for _, child in state[self].children do
			child:Clone().Parent = copy
		end
		state[copy].attributes = table.clone(state[self].attributes)
		return copy
	end,
	GetAttribute = function(self, name)
		return state[self].attributes[name]
	end,
	GetAttributes = function(self)
		return table.clone(state[self].attributes)
	end,
	SetAttribute = function(self, name, value)
		assert(typeof(value) ~= "table" and typeof(value) ~= "Instance", `a {typeof(value)} can't be an attribute`)
		state[self].attributes[name] = value
	end,
	GetAttributeChangedSignal = function()
		return (signal("attribute"))
	end,
	AddTag = function(self, tag)
		state[self].tags[tag] = true
	end,
	HasTag = function(self, tag)
		return state[self].tags[tag] == true
	end,
}

local function service(class)
	if not services[class] then
		assert(classes[class] and classes[class].flags:find("s"), `'{class}' is not a valid Service name`)
		services[class] = instance(class)
	end
	return services[class]
end
does.ServiceProvider = {
	GetService = function(_, class)
		return service(class)
	end,
}
local closing = {}
does.DataModel = {
	BindToClose = function(_, f)
		table.insert(closing, f)
	end,
}
-- Shuts the server down, as far as scripts can tell.
function close()
	for _, f in closing do
		f()
	end
end

game = instance("DataModel")
game.Name = "Game"
workspace = service("Workspace")
script = instance("Script")

-- What each ModuleScript returns.
modules = {}
function require(module)
	return assert(modules[module], "Requested module experienced an error while loading")
end

-- Players and what they send

-- What a client's InvokeServer gives it.
function invoke(remote, player, ...)
	return send_all(state[remote].props.OnServerInvoke(player, send_all(...)))
end

function join(name, id)
	local player = instance("Player")
	state[player].props.Name, state[player].props.UserId = name, id
	set_parent(player, service("Players"))
	fire(service("Players"), "PlayerAdded", player)
	return player
end
does.Players = {
	GetPlayers = function(self)
		return self:GetChildren()
	end,
	GetPlayerFromCharacter = function(self, character)
		return first(self:GetPlayers(), function(p)
			return p.Character == character
		end)
	end,
	GetPlayerByUserId = function(self, id)
		return first(self:GetPlayers(), function(p)
			return p.UserId == id
		end)
	end,
}
does.RemoteEvent = {
	FireServer = function(self, ...)
		fire(self, "OnServerEvent", service("Players").LocalPlayer, send_all(...))
	end,
	FireClient = function(self, player, ...)
		print(`to {player}:`, show(send_all(...)))
		fire(self, "OnClientEvent", send_all(...))
	end,
	FireAllClients = function(self, ...)
		print("to all:", show(send_all(...)))
		fire(self, "OnClientEvent", send_all(...))
	end,
}
does.UnreliableRemoteEvent = does.RemoteEvent
does.BindableEvent = {
	Fire = function(self, ...)
		fire(self, "Event", send_all(...))
	end,
}
does.RemoteFunction = {
	InvokeServer = function(self, ...)
		local answer = state[self].props.OnServerInvoke
		return send_all(answer(service("Players").LocalPlayer, send_all(...)))
	end,
}
does.BindableFunction = {
	Invoke = function(self, ...)
		return send_all(state[self].props.OnInvoke(send_all(...)))
	end,
}

-- Any values as text, with the names in order.
function show(...)
	local out = {}
	for i = 1, select("#", ...) do
		local x = select(i, ...)
		if typeof(x) == "table" then
			local keys, parts = {}, {}
			for key in x do
				table.insert(keys, key)
			end
			table.sort(keys, function(a, b)
				if real_type(a) == "number" and real_type(b) == "number" then
					return a < b
				end
				return tostring(a) < tostring(b)
			end)
			for _, key in keys do
				table.insert(parts, if real_type(key) == "number" then show(x[key]) else `{key}={show(x[key])}`)
			end
			table.insert(out, `\{{table.concat(parts, " ")}}`)
		else
			table.insert(out, tostring(x))
		end
	end
	return table.concat(out, " ")
end

-- Saved data

saved = {}
FAIL_SAVES = false
local function store_do(self, key, f)
	task.wait(0.1)
	if FAIL_SAVES then
		error("the data store is down", 0)
	end
	local all = saved[self.Name] or {}
	saved[self.Name] = all
	return f(all, key)
end
does.GlobalDataStore = {
	GetAsync = function(self, key)
		return store_do(self, key, function(all)
			return send(all[key], true)
		end)
	end,
	SetAsync = function(self, key, value)
		return store_do(self, key, function(all)
			all[key] = send(value, true)
			return "version 1"
		end)
	end,
	UpdateAsync = function(self, key, change)
		return store_do(self, key, function(all)
			local new = change(send(all[key], true))
			if new ~= nil then
				all[key] = send(new, true)
			end
			return send(new, true)
		end)
	end,
	IncrementAsync = function(self, key, by)
		return store_do(self, key, function(all)
			all[key] = (all[key] or 0) + by
			return all[key]
		end)
	end,
	RemoveAsync = function(self, key)
		return store_do(self, key, function(all)
			all[key] = nil
		end)
	end,
}
does.DataStoreService = {
	GetDataStore = function(_, name)
		local store = instance("DataStore")
		store.Name = name
		return store
	end,
}
local json = {}
does.HttpService = {
	JSONEncode = function(_, value)
		table.insert(json, (send(value, true)))
		return `json {#json}`
	end,
	JSONDecode = function(_, text)
		local value = json[tonumber(text:match("^json (%d+)$"))]
		if value == nil then
			error("Can't parse JSON", 0)
		end
		return send(value, true)
	end,
}
does.TweenService = {
	Create = function(_, object, _info, goals)
		local tween = instance("Tween")
		for key, value in goals do
			local info = assert(member(object.ClassName, key), `{key} can't be tweened`)
			check(`goal {key}`, info.parts[3], value)
		end
		state[tween].goals = { object, goals }
		return tween
	end,
}
does.TweenBase = {
	Play = function(self)
		local object, goals = table.unpack(state[self].goals or { self, {} })
		for key, value in goals do
			object[key] = value
		end
	end,
}

-- Lets time pass. `play` starts the script and then the test's own steps.
function step(seconds)
	local ends = now + seconds
	local running = coroutine.running()
	later(seconds, running)
	return coroutine.yield()
end
function play(main, steps)
	task.spawn(main)
	if steps then
		task.spawn(steps)
	end
	local count = 0
	while #queue > 0 and count < 100000 do
		count += 1
		local best = 1
		for i, item in queue do
			local b = queue[best]
			if item.at < b.at or (item.at == b.at and item.order < b.order) then
				best = i
			end
		end
		local item = table.remove(queue, best)
		local waited = item.at - now
		now = item.at
		if item.args.n > 0 then
			run(item.thread, table.unpack(item.args, 1, item.args.n))
		else
			run(item.thread, waited)
		end
	end
end
