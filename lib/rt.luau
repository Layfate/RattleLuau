-- RattleLuau's helpers. Each script gets only those that it uses.
-- A helper starts at column 0 with `function rt.` or `local`, and ends at the next one.

local function fail(message)
	error(message, 3)
end

function rt.panic(message)
	error(message, 2)
end

local function inexact()
	error("this number is past 2^53, where Luau can't hold whole numbers exactly", 3)
end

function rt.oob(list, i)
	error(`index out of bounds: the len is {#list} but the index is {i}`, 2)
end

function rt.index(list, i)
	local x = list[i + 1]
	if x == nil then
		fail(`index out of bounds: the len is {#list} but the index is {i}`)
	end
	return x
end

-- Puts the items in another order, given as places from 0.
function rt.reorder(list, order)
	local old = table.clone(list)
	for i, from in order do
		list[i] = old[from + 1]
	end
end

function rt.set(list, i, x)
	if i >= #list then
		fail(`index out of bounds: the len is {#list} but the index is {i}`)
	end
	list[i + 1] = x
end

function rt.at(list, i)
	if i >= #list then
		fail(`index out of bounds: the len is {#list} but the index is {i}`)
	end
	return i + 1
end

-- `Some(None)` and the like, where plain `nil` would mean `None`.
local nones, depth_of = {}, {}

local function none_at(depth)
	if nones[depth] == nil then
		nones[depth] = table.freeze({})
		depth_of[nones[depth]] = depth
	end
	return nones[depth]
end

function rt.slot(x)
	if x == nil then
		return none_at(1)
	end
	local depth = depth_of[x]
	return if depth then none_at(depth + 1) else x
end

function rt.unslot(x)
	local depth = depth_of[x]
	if depth == nil then
		return x
	end
	return nones[depth - 1]
end

-- A `&mut` to something that isn't a table: the table and the key that hold it.
function rt.load(ref)
	local x = ref.t[ref.k]
	for _ = 1, ref.s or 0 do
		x = rt.unslot(x)
	end
	return x
end

function rt.store(ref, x)
	for _ = 1, ref.s or 0 do
		x = rt.slot(x)
	end
	ref.t[ref.k] = x
end

function rt.deeper(ref, by)
	return { t = ref.t, k = ref.k, s = (ref.s or 0) + by }
end

function rt.assign(to, from)
	if to == from then
		return
	end
	table.clear(to)
	for k, v in from do
		to[k] = v
	end
end

function rt.deep(x)
	if type(x) ~= "table" or table.isfrozen(x) then
		return x
	end
	local out = {}
	for k, v in x do
		out[k] = rt.deep(v)
	end
	return out
end

function rt.unwrap(x)
	if x == nil then
		fail("called `Option::unwrap()` on a `None` value")
	end
	return x
end

function rt.expect(x, message)
	if x == nil then
		fail(message)
	end
	return x
end

function rt.cmp(a, b)
	if a < b then
		return "Less"
	elseif a > b then
		return "Greater"
	elseif a == b then
		return "Equal"
	end
	return nil
end

function rt.total_cmp(a, b)
	local function rank(x)
		-- NaN comes last, and -0 before 0.
		return if x ~= x then 2 else if x == 0 and 1 / x < 0 then -1 else 0
	end
	if a ~= a or b ~= b then
		return rt.cmp(rank(a), rank(b))
	elseif a == b then
		return rt.cmp(rank(a), rank(b))
	end
	return rt.cmp(a, b)
end

-- Numbers

local scratch = buffer.create(4)

function rt.f32(x)
	buffer.writef32(scratch, 0, x)
	return buffer.readf32(scratch, 0)
end

function rt.trunc(x)
	return (if x < 0 then math.ceil(x) else math.floor(x)) + 0
end

function rt.floor(x)
	return if x == 0 then x else math.floor(x)
end

function rt.ceil(x)
	return math.ceil(x)
end

function rt.trunc_f(x)
	return if x < 0 then math.ceil(x) elseif x > 0 then math.floor(x) else x
end

function rt.round(x)
	if x - x ~= 0 or math.abs(x) >= 4503599627370496 then
		return x
	end
	local whole = rt.trunc_f(x)
	if math.abs(x - whole) >= 0.5 then
		return whole + math.sign(x)
	end
	return whole
end

function rt.min(a, b)
	return if a ~= a or b < a then b else a
end

function rt.max(a, b)
	return if a ~= a or b > a then b else a
end

function rt.div(a, b)
	if b == 0 then
		fail("attempt to divide by zero")
	end
	return a // b
end

function rt.rem(a, b)
	if b == 0 then
		fail("attempt to calculate the remainder with a divisor of zero")
	end
	return a % b
end

function rt.rem_euclid(a, b)
	if b == 0 then
		fail("attempt to calculate the remainder with a divisor of zero")
	end
	return a % math.abs(b) + 0
end

function rt.exact(x)
	if x > 9007199254740992 or x < -9007199254740992 then
		inexact()
	end
	return x
end

function rt.exact_unsigned(x)
	if x > 9007199254740992 or x < 0 then
		inexact()
	end
	return x
end

function rt.checked(x, lo, hi)
	return if x < lo or x > hi then nil else x
end

function rt.checked_unsigned(x)
	if x > 9007199254740992 then
		inexact()
	end
	return if x < 0 then nil else x
end

function rt.clamped(x, lo, hi)
	return if x < lo then lo elseif x > hi then hi else x
end

function rt.clamped_unsigned(x)
	if x > 9007199254740992 then
		inexact()
	end
	return if x < 0 then 0 else x
end

function rt.wrap(x, bits, signed)
	local size = 2 ^ bits
	x %= size
	return if signed and x >= size / 2 then x - size else x
end

function rt.wrapping_mul(a, b, bits, signed)
	-- In two halves, since a product may need 64 bits.
	local size = 2 ^ bits
	a, b = a % size, b % size
	return rt.wrap((a // 65536 * b % size * 65536 + a % 65536 * b) % size, bits, signed)
end

function rt.to_int(x, lo, hi)
	if x ~= x then
		return 0
	end
	return if x <= lo then lo elseif x >= hi then hi else rt.trunc(x)
end

function rt.to_wide(x, signed)
	if x ~= x or (x < 0 and not signed) then
		return 0
	end
	if math.abs(x) > 9007199254740992 then
		inexact()
	end
	return rt.trunc(x)
end

function rt.bits_wide(op, a, b, signed)
	-- 64 bits as two halves. `bit32` takes a negative half as its two's complement.
	local low = op(a % 4294967296, b % 4294967296)
	local high = op(a // 4294967296 % 4294967296, b // 4294967296 % 4294967296)
	if signed and high >= 2147483648 then
		high -= 4294967296
	end
	local x = high * 4294967296 + low
	if x > 9007199254740992 or x < -9007199254740992 then
		inexact()
	end
	return x
end

function rt.count_ones(x, bits)
	x %= 2 ^ bits
	local n = 0
	while x > 0 do
		n += x % 2
		x //= 2
	end
	return n
end

function rt.leading_zeros(x, bits)
	return bit32.countlz(x % 2 ^ bits) - (32 - bits)
end

function rt.trailing_zeros(x, bits)
	return math.min(bit32.countrz(x % 2 ^ bits), bits)
end

function rt.parse_int(s, radix, lo, hi, wide)
	local i, negative = 1, false
	if s == "" then
		return { nil, 0 }
	end
	local first = string.sub(s, 1, 1)
	if first == "+" or (first == "-" and lo < 0) then
		negative = first == "-"
		i = 2
	end
	if i > #s then
		return { nil, 1 }
	end
	local limit = if wide then (if lo < 0 then 2 ^ 63 else 2 ^ 64) else (if negative then -lo else hi)
	local x = 0
	for at = i, #s do
		local digit = rt.to_digit(string.sub(s, at, at), radix)
		if digit == nil then
			return { nil, 1 }
		end
		x = x * radix + digit
		if x > limit then
			return { nil, if negative then 3 else 2 }
		end
	end
	if x > 9007199254740992 then
		inexact()
	end
	return { if negative then 0 - x else x, 0 }
end

function rt.parse_float(s)
	local sign, rest = string.match(s, "^([+-]?)(.*)$")
	local word = string.lower(rest)
	local x = nil
	if word == "inf" or word == "infinity" then
		x = math.huge
	elseif word == "nan" then
		x = 0 / 0
	else
		local digits = string.match(rest, "^(.-)[eE][+-]?%d+$") or rest
		if string.find(digits, "^%d+%.?%d*$") or string.find(digits, "^%.%d+$") then
			x = tonumber(rest)
		end
	end
	return if x and sign == "-" then -x else x
end

-- Characters

function rt.char_is(c, pattern)
	if #c > 1 then
		fail(`RattleLuau can't tell what kind of character \`{c}\` is, since it isn't ASCII`)
	end
	return string.find(c, pattern) ~= nil
end

local spaces = "\t\n\v\f\r \u{85}\u{A0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}"

function rt.is_space(c)
	return string.find(spaces, c, 1, true) ~= nil
end

function rt.to_digit(c, radix)
	if not string.find(c, "^%w$") then
		return nil
	end
	local digit = tonumber(c, 36)
	return if digit < radix then digit else nil
end

function rt.from_digit(n, radix)
	return if n < radix then string.sub("0123456789abcdefghijklmnopqrstuvwxyz", n + 1, n + 1) else nil
end

function rt.char_from(n)
	return if n > 0x10FFFF or (n >= 0xD800 and n < 0xE000) then nil else utf8.char(n)
end

-- Text

function rt.upper(s)
	if string.find(s, "[\128-\255]") then
		fail("RattleLuau can only change the case of ASCII text")
	end
	return string.upper(s)
end

function rt.lower(s)
	if string.find(s, "[\128-\255]") then
		fail("RattleLuau can only change the case of ASCII text")
	end
	return string.lower(s)
end

function rt.is_boundary(s, i)
	if i == 0 or i == #s then
		return true
	end
	local byte = string.byte(s, i + 1)
	return byte ~= nil and (byte < 128 or byte >= 192)
end

function rt.str_slice(s, lo, hi)
	if lo > hi then
		fail(`begin <= end ({lo} <= {hi}) when slicing \`{s}\``)
	elseif hi > #s then
		fail(`byte index {hi} is out of bounds of \`{s}\``)
	elseif not (rt.is_boundary(s, lo) and rt.is_boundary(s, hi)) then
		fail(`byte index {if rt.is_boundary(s, lo) then hi else lo} is not a char boundary of \`{s}\``)
	end
	return string.sub(s, lo + 1, hi)
end

function rt.bytes(s)
	local out = table.create(#s)
	for i = 1, #s do
		out[i] = string.byte(s, i)
	end
	return out
end

function rt.from_utf8_lossy(bytes)
	local out = table.create(#bytes)
	for i, byte in ipairs(bytes) do
		out[i] = string.char(byte)
	end
	local s = table.concat(out)
	if utf8.len(s) == nil then
		fail("these bytes aren't valid UTF-8")
	end
	return s
end

local char_pattern = "[%z\1-\127\194-\244][\128-\191]*"

local function char_list(s)
	local out = {}
	for c in string.gmatch(s, char_pattern) do
		table.insert(out, c)
	end
	return out
end

function rt.chars(s)
	return rt.iter(char_list(s))
end

function rt.char_indices(s)
	local out, at = {}, 0
	for _, c in char_list(s) do
		table.insert(out, { at, c })
		at += #c
	end
	return rt.iter(out)
end

function rt.trim_start(s)
	for at, code in utf8.codes(s) do
		if not rt.is_space(utf8.char(code)) then
			return string.sub(s, at)
		end
	end
	return ""
end

function rt.trim_end(s)
	return rt.str_trim_end(s, rt.is_space)
end

function rt.trim(s)
	return rt.trim_end(rt.trim_start(s))
end

function rt.any_char(chars)
	return function(c)
		return table.find(chars, c) ~= nil
	end
end

-- The first match at or after a position, as its first and its last byte.
local function find_from(s: string, pattern: any, at: number): (any, any)
	if at > #s + 1 then
		return nil
	elseif type(pattern) == "string" then
		if pattern == "" then
			return at, at - 1
		end
		return string.find(s, pattern, at, true)
	end
	while at <= #s do
		local c = string.match(s, char_pattern, at)
		if pattern(c) then
			return at, at + #c - 1
		end
		at += #c
	end
	return nil
end

-- Where to look after a match, which may be empty.
local function after(s, first, last)
	if last >= first then
		return last + 1
	end
	return first + math.max(#(string.match(s, char_pattern, first) or ""), 1)
end

function rt.str_find(s, pattern)
	return (find_from(s, pattern, 1))
end

function rt.str_index(s, pattern)
	local first = find_from(s, pattern, 1)
	return if first then first - 1 else nil
end

local function find_last(s, pattern)
	if pattern == "" then
		return #s + 1, #s
	end
	local first, last = nil, nil
	local a, b = find_from(s, pattern, 1)
	while a do
		first, last = a, b
		a, b = find_from(s, pattern, a + #string.match(s, char_pattern, a))
	end
	return first, last
end

function rt.str_rindex(s, pattern)
	local first = find_last(s, pattern)
	return if first then first - 1 else nil
end

function rt.str_split(s, pattern, limit)
	local out, start = {}, 1
	if limit == 0 then
		return rt.iter(out)
	end
	local first, last = find_from(s, pattern, 1)
	while first and #out + 1 ~= limit do
		table.insert(out, string.sub(s, start, first - 1))
		start = last + 1
		first, last = find_from(s, pattern, after(s, first, last))
	end
	table.insert(out, string.sub(s, start))
	return rt.iter(out)
end

function rt.str_split_end(s, pattern)
	local out = rt.collect(rt.str_split(s, pattern))
	if out[#out] == "" then
		table.remove(out)
	end
	return rt.iter(out)
end

function rt.str_rsplitn(s, limit, pattern)
	local all = rt.collect(rt.str_split(s, pattern))
	local starts, at = {}, 1
	local first, last = find_from(s, pattern, 1)
	for i = 1, #all do
		starts[i] = at
		if first then
			at = last + 1
			first, last = find_from(s, pattern, after(s, first, last))
		end
	end
	local out = {}
	for i = #all, 1, -1 do
		if #out == limit then
			break
		end
		if #out == limit - 1 then
			table.insert(out, string.sub(s, 1, starts[i] + #all[i] - 1))
		else
			table.insert(out, all[i])
		end
	end
	return rt.iter(out)
end

function rt.str_split_inclusive(s, pattern)
	local out, start = {}, 1
	local first, last = find_from(s, pattern, 1)
	while first do
		table.insert(out, string.sub(s, start, last))
		start = last + 1
		first, last = find_from(s, pattern, after(s, first, last))
	end
	if start <= #s then
		table.insert(out, string.sub(s, start))
	end
	return rt.iter(out)
end

function rt.str_matches(s, pattern)
	local out = {}
	local first, last = find_from(s, pattern, 1)
	while first do
		table.insert(out, { first - 1, string.sub(s, first, last) })
		first, last = find_from(s, pattern, after(s, first, last))
	end
	return rt.iter(out)
end

function rt.str_split_once(s, pattern)
	local first, last = find_from(s, pattern, 1)
	return if first then { string.sub(s, 1, first - 1), string.sub(s, last + 1) } else nil
end

function rt.str_rsplit_once(s, pattern)
	local first, last = find_last(s, pattern)
	return if first then { string.sub(s, 1, first - 1), string.sub(s, last + 1) } else nil
end

function rt.str_replace(s, pattern, to, limit)
	local out, start, count = {}, 1, 0
	local first, last = find_from(s, pattern, 1)
	while first and count ~= limit do
		table.insert(out, string.sub(s, start, first - 1))
		table.insert(out, to)
		start = last + 1
		count += 1
		first, last = find_from(s, pattern, after(s, first, last))
	end
	table.insert(out, string.sub(s, start))
	return table.concat(out)
end

function rt.str_prefix(s, pattern)
	if type(pattern) == "string" then
		return if string.sub(s, 1, #pattern) == pattern then string.sub(s, #pattern + 1) else nil
	end
	local c = string.match(s, char_pattern)
	return if c and pattern(c) then string.sub(s, #c + 1) else nil
end

function rt.str_suffix(s, pattern)
	if type(pattern) == "string" then
		return if #s >= #pattern and string.sub(s, #s - #pattern + 1) == pattern
			then string.sub(s, 1, #s - #pattern)
			else nil
	end
	local c = string.match(s, char_pattern .. "$")
	return if c and pattern(c) then string.sub(s, 1, #s - #c) else nil
end

function rt.str_trim_start(s, pattern)
	local rest = rt.str_prefix(s, pattern)
	while rest and rest ~= s do
		s = rest
		rest = rt.str_prefix(s, pattern)
	end
	return s
end

function rt.str_trim_end(s, pattern)
	local rest = rt.str_suffix(s, pattern)
	while rest and rest ~= s do
		s = rest
		rest = rt.str_suffix(s, pattern)
	end
	return s
end

function rt.words(s)
	local out = {}
	for _, word in rt.collect(rt.str_split(s, rt.is_space)) do
		if word ~= "" then
			table.insert(out, word)
		end
	end
	return rt.iter(out)
end

function rt.lines(s)
	local out = rt.collect(rt.str_split_end(s, "\n"))
	for i, line in ipairs(out) do
		-- Only a line that ends in `\n` loses its `\r`.
		if string.sub(line, -1) == "\r" and (i < #out or string.sub(s, -1) == "\n") then
			out[i] = string.sub(line, 1, -2)
		end
	end
	return rt.iter(out)
end

-- Lists

function rt.filled(x, n, clone)
	local out = table.create(n, x)
	if clone then
		for i = 2, n do
			out[i] = clone(x)
		end
	end
	return out
end

function rt.filled_by(n, make)
	local out = table.create(n)
	for i = 1, n do
		out[i] = make()
	end
	return out
end

function rt.clone_list(list, clone)
	if not clone then
		return table.clone(list)
	end
	local out = table.create(#list)
	for i, x in ipairs(list) do
		out[i] = clone(x)
	end
	return out
end

function rt.map_list(list, f)
	local out = table.create(#list)
	for i, x in ipairs(list) do
		out[i] = f(x)
	end
	return out
end

function rt.rotate(list, n)
	local front = table.move(list, 1, n, 1, {})
	table.move(list, n + 1, #list, 1)
	table.move(front, 1, n, #list - n + 1, list)
end

function rt.last(list)
	return list[#list]
end

function rt.slice(list, lo, hi)
	if lo > hi then
		fail(`slice index starts at {lo} but ends at {hi}`)
	elseif hi > #list then
		fail(`range end index {hi} out of range for slice of length {#list}`)
	end
	return table.move(list, lo + 1, hi, 1, table.create(hi - lo))
end

function rt.vec_insert(list, i, x)
	if i > #list then
		fail(`insertion index (is {i}) should be <= len (is {#list})`)
	end
	table.insert(list, i + 1, x)
end

function rt.vec_remove(list, i)
	if i >= #list then
		fail(`removal index (is {i}) should be < len (is {#list})`)
	end
	return table.remove(list, i + 1)
end

function rt.vec_swap_remove(list, i)
	local n = #list
	if i >= n then
		fail(`swap_remove index (is {i}) should be < len (is {n})`)
	end
	local x = list[i + 1]
	list[i + 1] = list[n]
	list[n] = nil
	return x
end

function rt.vec_truncate(list, n)
	for i = #list, n + 1, -1 do
		list[i] = nil
	end
end

function rt.vec_append(list, other)
	table.move(other, 1, #other, #list + 1, list)
	table.clear(other)
end

function rt.vec_drain(list, lo, hi)
	local out = rt.slice(list, lo, hi)
	local n = #list
	table.move(list, hi + 1, n, lo + 1)
	for i = n, n - (hi - lo) + 1, -1 do
		list[i] = nil
	end
	return rt.iter(out)
end

function rt.vec_split_off(list, at)
	local n = #list
	if at > n then
		fail(`\`at\` split index (is {at}) should be <= len (is {n})`)
	end
	local out = table.move(list, at + 1, n, 1, {})
	for i = n, at + 1, -1 do
		list[i] = nil
	end
	return out
end

function rt.vec_retain(list, keep)
	local n, kept = #list, 0
	for i = 1, n do
		local x = list[i]
		if keep(x) then
			kept += 1
			list[kept] = x
		end
	end
	for i = n, kept + 1, -1 do
		list[i] = nil
	end
end

function rt.vec_swap(list, a, b)
	local n = #list
	if a >= n or b >= n then
		fail(`index out of bounds: the len is {n} but the index is {if a >= n then a else b}`)
	end
	list[a + 1], list[b + 1] = list[b + 1], list[a + 1]
end

function rt.vec_reverse(list)
	local n = #list
	for i = 1, n // 2 do
		list[i], list[n + 1 - i] = list[n + 1 - i], list[i]
	end
end

-- A merge sort, since `table.sort` may swap equal items.
function rt.sort_by(list, compare)
	local n, width = #list, 1
	local from, to = list, table.create(n)
	while width < n do
		for lo = 1, n, 2 * width do
			local mid, hi = math.min(lo + width, n + 1), math.min(lo + 2 * width, n + 1)
			local a, b = lo, mid
			for i = lo, hi - 1 do
				if a < mid and (b >= hi or compare(from[a], from[b]) ~= "Greater") then
					to[i] = from[a]
					a += 1
				else
					to[i] = from[b]
					b += 1
				end
			end
		end
		from, to = to, from
		width *= 2
	end
	if from ~= list then
		table.move(from, 1, n, 1, list)
	end
end

-- Iterators: `next` gives the next item or `nil`, and `back` the last one.

function rt.iter(list)
	local i, n = 0, #list
	return {
		next = function()
			if i >= n then
				return nil
			end
			i += 1
			return list[i]
		end,
		back = function()
			if i >= n then
				return nil
			end
			n -= 1
			return list[n + 1]
		end,
		len = function()
			return n - i
		end,
	}
end

function rt.from_next(next)
	return { next = next }
end

function rt.collect(it)
	local out = {}
	for x in it.next do
		table.insert(out, x)
	end
	return out
end

-- Reads an iterator whole, for one that can't tell its end.
local function read(it)
	local all = rt.iter(rt.collect(it))
	it.next, it.back, it.len = all.next, all.back, all.len
end

-- The text that an iterator over characters still has to give.
function rt.text_left(it)
	local list = rt.collect(it)
	local all = rt.iter(list)
	it.next, it.back, it.len = all.next, all.back, all.len
	return table.concat(list)
end

function rt.back(it)
	if not it.back then
		read(it)
	end
	return it.back
end

function rt.iter_len(it)
	if not it.len then
		read(it)
	end
	return it.len()
end

function rt.count(it)
	local n = 0
	for _ in it.next do
		n += 1
	end
	return n
end

function rt.once(x)
	return rt.iter({ x })
end

function rt.indexed(n, get)
	local i = 0
	return {
		next = function()
			if i >= n then
				return nil
			end
			i += 1
			return get(i - 1)
		end,
		back = function()
			if i >= n then
				return nil
			end
			n -= 1
			return get(n)
		end,
		len = function()
			return n - i
		end,
	}
end

function rt.range(a, b)
	return {
		next = function()
			if a >= b then
				return nil
			end
			a += 1
			return a - 1
		end,
		back = function()
			if a >= b then
				return nil
			end
			b -= 1
			return b
		end,
		len = function()
			return math.max(b - a, 0)
		end,
	}
end

function rt.range_inclusive(range)
	return rt.range(range.start, range.end_ + 1)
end

function rt.next_inclusive(range)
	local x = range.start
	if x > range.end_ then
		return nil
	end
	range.start += 1
	return x
end

function rt.cbrt(x)
	local y = math.sign(x) * math.abs(x) ^ (1 / 3)
	if y == 0 or y - y ~= 0 then
		return x
	end
	return y - (y * y * y - x) / (3 * y * y)
end

function rt.back_inclusive(range)
	local x = range.end_
	if range.start > x then
		return nil
	end
	range.end_ -= 1
	return x
end

function rt.back_char(range)
	local x = range.end_
	if range.done or range.start > x then
		return nil
	end
	if range.start == x then
		range.done = true
	else
		local code = utf8.codepoint(x) - 1
		range.end_ = utf8.char(if code == 0xDFFF then 0xD7FF else code)
	end
	return x
end

function rt.next_range(range)
	local x = range.start
	if x >= range.end_ then
		return nil
	end
	range.start += 1
	return x
end

-- The character after one, past the gap that UTF-8 leaves out.
local function next_char(x)
	local code = utf8.codepoint(x) + 1
	return utf8.char(if code == 0xD800 then 0xE000 else code)
end

function rt.next_char(range)
	local x = range.start
	if range.done or x > range.end_ then
		return nil
	end
	if x == range.end_ then
		range.done = true
	else
		range.start = next_char(x)
	end
	return x
end

function rt.range_chars(range, less)
	local out = {}
	for code = utf8.codepoint(range.start), utf8.codepoint(range.end_) - less do
		if code < 0xD800 or code > 0xDFFF then
			table.insert(out, utf8.char(code))
		end
	end
	return rt.iter(out)
end

function rt.map(it, f)
	return {
		next = function()
			local x = it.next()
			if x == nil then
				return nil
			end
			return f(x)
		end,
		back = function()
			local x = rt.back(it)()
			if x == nil then
				return nil
			end
			return f(x)
		end,
		len = function()
			return rt.iter_len(it)
		end,
	}
end

function rt.filter(it, keep)
	return {
		next = function()
			for x in it.next do
				if keep(x) then
					return x
				end
			end
			return nil
		end,
		back = function()
			for x in rt.back(it) do
				if keep(x) then
					return x
				end
			end
			return nil
		end,
	}
end

function rt.filter_map(it, f)
	return {
		next = function()
			for x in it.next do
				local y = f(x)
				if y ~= nil then
					return y
				end
			end
			return nil
		end,
		back = function()
			for x in rt.back(it) do
				local y = f(x)
				if y ~= nil then
					return y
				end
			end
			return nil
		end,
	}
end

function rt.inspect(it, f)
	return rt.map(it, function(x)
		f(x)
		return x
	end)
end

function rt.enumerate(it, nullable)
	local i = 0
	return {
		next = function()
			local x = it.next()
			if x == nil then
				return nil
			end
			i += 1
			return { i - 1, if nullable then rt.unslot(x) else x }
		end,
		back = function()
			local n = rt.iter_len(it)
			local x = rt.back(it)()
			if x == nil then
				return nil
			end
			return { i + n - 1, if nullable then rt.unslot(x) else x }
		end,
		len = function()
			return rt.iter_len(it)
		end,
	}
end

function rt.zip(a, b, a_nullable, b_nullable)
	local function pair(x, y)
		if x == nil or y == nil then
			return nil
		end
		return { if a_nullable then rt.unslot(x) else x, if b_nullable then rt.unslot(y) else y }
	end
	return {
		next = function()
			local x = a.next()
			if x == nil then
				return nil
			end
			return pair(x, b.next())
		end,
		back = function()
			local n, m = rt.iter_len(a), rt.iter_len(b)
			for _ = m + 1, n do
				rt.back(a)()
			end
			for _ = n + 1, m do
				rt.back(b)()
			end
			return pair(rt.back(a)(), rt.back(b)())
		end,
		len = function()
			return math.min(rt.iter_len(a), rt.iter_len(b))
		end,
	}
end

function rt.chain(a, b)
	return {
		next = function()
			local x = a.next()
			if x == nil then
				return b.next()
			end
			return x
		end,
		back = function()
			local x = rt.back(b)()
			if x == nil then
				return rt.back(a)()
			end
			return x
		end,
	}
end

function rt.rev(it)
	return {
		next = function()
			return rt.back(it)()
		end,
		back = function()
			return it.next()
		end,
		len = function()
			return rt.iter_len(it)
		end,
	}
end

function rt.take(it, n)
	return {
		next = function()
			if n <= 0 then
				return nil
			end
			n -= 1
			return it.next()
		end,
	}
end

function rt.skip(it, n)
	local function skip()
		while n > 0 do
			n -= 1
			if it.next() == nil then
				n = 0
			end
		end
	end
	return {
		next = function()
			skip()
			return it.next()
		end,
		back = function()
			skip()
			return rt.back(it)()
		end,
		len = function()
			skip()
			return rt.iter_len(it)
		end,
	}
end

function rt.step_by(it, n)
	if n == 0 then
		fail("assertion failed: step != 0")
	end
	local first = true
	return {
		next = function()
			if first then
				first = false
				return it.next()
			end
			for _ = 2, n do
				if it.next() == nil then
					return nil
				end
			end
			return it.next()
		end,
	}
end

function rt.take_while(it, keep)
	local done = false
	return {
		next = function()
			local x = nil
			if not done then
				x = it.next()
			end
			if x == nil or not keep(x) then
				done = true
				return nil
			end
			return x
		end,
	}
end

function rt.skip_while(it, drop)
	local started = false
	return {
		next = function()
			if started then
				return it.next()
			end
			started = true
			for x in it.next do
				if not drop(x) then
					return x
				end
			end
			return nil
		end,
	}
end

-- Looks at the next item. The iterator gives it again, and then goes on as before.
function rt.peek(it)
	if it.peeked then
		return it.peeked[1]
	end
	local next, back, len = it.next, it.back, it.len
	local x = next()
	it.peeked = { x }
	local function restore()
		it.peeked, it.next, it.back, it.len = nil, next, back, len
	end
	it.next = function()
		restore()
		return x
	end
	it.back = function()
		local y = rt.back({ next = next, back = back, len = len })()
		if y == nil then
			restore()
			return x
		end
		return y
	end
	it.len = function()
		return rt.iter_len({ next = next, back = back, len = len }) + (if x == nil then 0 else 1)
	end
	if back == nil or len == nil then
		-- They would read the rest, and leave `next` with nothing.
		it.back, it.len = nil, nil
	end
	return x
end

-- Maps

local ids, next_id = setmetatable({}, { __mode = "k" }), 0

function rt.join_keys(keys)
	local out = {}
	for i, key in ipairs(keys) do
		local kind = type(key)
		if kind == "string" then
			out[i] = `s{#key}:{key}`
		elseif kind == "number" or kind == "boolean" then
			out[i] = `{key},`
		else
			if not ids[key] then
				next_id += 1
				ids[key] = next_id
			end
			out[i] = `#{ids[key]},`
		end
	end
	return `({table.concat(out)})`
end

function rt.hash_keys(map)
	local out = table.create(map.n)
	for key in map.v do
		table.insert(out, key)
	end
	return out
end

function rt.map_keys(map)
	local out = rt.hash_keys(map)
	if map.k then
		for i, key in ipairs(out) do
			out[i] = map.k[key]
		end
	end
	return rt.iter(out)
end

function rt.map_values(map)
	local out = table.create(map.n)
	for _, x in map.v do
		table.insert(out, x)
	end
	return rt.iter(out)
end

function rt.map_iter(map, nullable)
	local out = table.create(map.n)
	for key, x in map.v do
		table.insert(out, { if map.k then map.k[key] else key, if nullable then rt.unslot(x) else x })
	end
	return rt.iter(out)
end

-- Printing

-- Luau can only print whole lines, so a part of one waits for the rest.
local partial = ""
function rt.print(s)
	local lines = string.split(partial .. s, "\n")
	partial = table.remove(lines)
	if #lines > 0 then
		print(table.concat(lines, "\n"))
	end
end

function rt.flush()
	if partial ~= "" then
		print(partial)
		partial = ""
	end
end

function rt.warn(s)
	if warn then
		warn(s)
	else
		print(s)
	end
end

function rt.show(x, fmt, spec)
	local f = if spec then table.clone(spec) else {}
	f.out = {}
	if fmt(x, f).tag == "Err" then
		fail("a Display implementation returned an error unexpectedly: Error")
	end
	return table.concat(f.out)
end

function rt.write(f, s)
	if f.indent and s ~= "" then
		-- Inside `{:#?}`: each line starts a level deeper.
		local text = if f.fresh then "    " .. s else s
		f.fresh = string.sub(s, -1) == "\n"
		local body = if f.fresh then string.sub(text, 1, -2) else text
		s = string.gsub(body, "\n", "\n    ") .. (if f.fresh then "\n" else "")
		return rt.write(f.indent, s)
	end
	table.insert(f.out, s)
	return { tag = "Ok" }
end

-- Pads text to the width that is asked for.
local function padded(f, s, align)
	local missing = (f.width or 0) - utf8.len(s)
	if missing <= 0 then
		return s
	end
	local fill = f.fill or " "
	align = f.align or align
	if align == "<" then
		return s .. string.rep(fill, missing)
	elseif align == ">" then
		return string.rep(fill, missing) .. s
	end
	return string.rep(fill, missing // 2) .. s .. string.rep(fill, missing - missing // 2)
end

function rt.pad(f, s)
	if f.precision and utf8.len(s) > f.precision then
		s = string.sub(s, 1, utf8.offset(s, f.precision + 1) - 1)
	end
	return rt.write(f, padded(f, s, "<"))
end

-- Writes a number, whose sign and prefix come before any zeros.
local function number_text(f, negative, prefix, digits)
	local sign = (if negative then "-" elseif f.plus then "+" else "") .. prefix
	if f.zero then
		return sign .. string.rep("0", (f.width or 0) - #sign - #digits) .. digits
	end
	return padded(f, sign .. digits, ">")
end

function rt.fmt_int(f, x)
	return rt.write(f, number_text(f, x < 0, "", tostring(math.abs(x))))
end

function rt.fmt_radix(f, x, radix, prefix, bits, upper)
	if x < 0 then
		if bits == 64 then
			inexact()
		end
		x += 2 ^ bits
	end
	local digits = if x == 0 then "0" else ""
	while x > 0 do
		digits = rt.from_digit(x % radix, radix) .. digits
		x //= radix
	end
	return rt.write(f, number_text(f, false, if f.alt then prefix else "", if upper then string.upper(digits) else digits))
end

-- The shortest digits that read back as the number, without its sign.
local function float_text(x, debug, single)
	if x ~= x then
		return "NaN"
	end
	x = math.abs(x)
	if x == math.huge then
		return "inf"
	end
	local text = string.format("%.16e", x)
	for precision = 0, 16 do
		local try = string.format(`%.{precision}e`, x)
		local back = tonumber(try)
		if (if single then rt.f32(back) else back) == x then
			text = try
			break
		end
	end
	local whole, fraction, exponent = string.match(text, "^(%d)%.?(%d*)e([+-]%d+)$")
	local digits, power = whole .. fraction, tonumber(exponent)
	if debug and x ~= 0 and (x >= 1e16 or x < 1e-4) then
		return whole .. (if fraction == "" then "" else "." .. fraction) .. "e" .. tostring(power)
	elseif power < 0 then
		return "0." .. string.rep("0", -power - 1) .. digits
	elseif #digits <= power + 1 then
		return digits .. string.rep("0", power + 1 - #digits) .. (if debug then ".0" else "")
	end
	return string.sub(digits, 1, power + 1) .. "." .. string.sub(digits, power + 2)
end

function rt.float(x, debug, single)
	return (if x < 0 or (x == 0 and 1 / x < 0) then "-" else "") .. float_text(x, debug, single)
end

function rt.fixed(x, precision)
	if x - x ~= 0 then
		return rt.float(x)
	end
	return string.format(`%.{precision}f`, x)
end

function rt.fmt_float(f, x, debug, single)
	local negative = x < 0 or (x == 0 and 1 / x < 0)
	local digits = float_text(x, debug, single)
	if f.precision and x - x == 0 then
		digits = string.format(`%.{f.precision}f`, math.abs(x))
	end
	if x ~= x then
		return rt.write(f, padded({ width = f.width, fill = f.fill, align = f.align }, "NaN", ">"))
	elseif x - x ~= 0 then
		local plain = { width = f.width, fill = f.fill, align = f.align, plus = f.plus }
		return rt.write(f, number_text(plain, negative, "", digits))
	end
	return rt.write(f, number_text(f, negative, "", digits))
end

function rt.quote(s, mark)
	local out = string.gsub(s, `[%c\\{mark}]`, function(c)
		local short = { ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t", ["\\"] = "\\\\", ["\0"] = "\\0", [mark] = "\\" .. mark }
		return short[c] or string.format("\\u{%x}", string.byte(c))
	end)
	return mark .. out .. mark
end

function rt.debug_struct(f, name)
	rt.write(f, name)
	return { f = f, open = " {", close = "}", space = " ", any = false }
end

function rt.debug_tuple(f, name)
	rt.write(f, name)
	return { f = f, open = "(", close = ")", space = "", any = false, bare = name == "" }
end

function rt.debug_list(f, open, close)
	rt.write(f, open)
	return { f = f, open = "", close = close, space = "", any = false, list = true }
end

local function debug_item(d, write)
	local f = d.f
	if f.alt then
		if not d.any then
			rt.write(f, d.open .. "\n")
		end
		local inner = table.clone(f)
		inner.indent, inner.fresh = f, true
		write(inner)
		rt.write(inner, ",\n")
	else
		rt.write(f, if d.any then ", " else d.open .. d.space)
		write(f)
	end
	d.one = not d.any
	d.any = true
	return d
end

function rt.debug_field(d, x, fmt, name)
	return debug_item(d, function(f)
		if name then
			rt.write(f, name .. ": ")
		end
		fmt(x, f)
	end)
end

function rt.debug_entry(d, key, key_fmt, x, fmt)
	return debug_item(d, function(f)
		key_fmt(key, f)
		rt.write(f, ": ")
		fmt(x, f)
	end)
end

function rt.debug_finish(d)
	if d.any then
		if d.bare and d.one and not d.f.alt then
			rt.write(d.f, ",")
		end
		return rt.write(d.f, (if d.f.alt then "" else d.space) .. d.close)
	end
	return rt.write(d.f, if d.list then d.close else "")
end

-- Values from outside the script

-- Where the value that is being read sits, as in `items.2.name`.
local path = {}

function rt.bad(x, what)
	local at = if #path > 0 then `{table.concat(path, ".")}: ` else ""
	error(`{at}expected {what}, got {if x == nil then "nothing" else typeof(x)}`, 0)
end

function rt.part(x, key, read)
	table.insert(path, if type(key) == "number" then tostring(key - 1) else key)
	local value = read(x[key])
	table.remove(path)
	return value
end

-- `true` and the value, or `false` and what is wrong with it.
local function try_read(read, x)
	table.clear(path)
	return pcall(read, x)
end

function rt.read_any(x)
	return x
end

function rt.read_nothing()
	return nil
end

function rt.read_typeof(x, name)
	if typeof(x) ~= name then
		rt.bad(x, `a {name}`)
	end
	return x
end

function rt.read_table(x)
	return rt.read_typeof(x, "table")
end

function rt.read_number(x)
	return rt.read_typeof(x, "number")
end

function rt.read_bool(x)
	return rt.read_typeof(x, "boolean")
end

function rt.read_text(x)
	if type(x) ~= "string" or not utf8.len(x) then
		rt.bad(x, "text")
	end
	return x
end

function rt.read_char(x)
	if type(x) ~= "string" or utf8.len(x) ~= 1 then
		rt.bad(x, "one character")
	end
	return x
end

function rt.read_name(x, what, names)
	if not table.find(names, x) then
		rt.bad(x, `the name of a \`{what}\``)
	end
	return x
end

function rt.read_item(x, of)
	if typeof(x) ~= "EnumItem" or x.EnumType ~= of then
		rt.bad(x, `an item of {of}`)
	end
	return x
end

function rt.read_instance(x, class)
	if typeof(x) ~= "Instance" or not x:IsA(class) then
		rt.bad(x, `a {class}`)
	end
	return x
end

function rt.read_list(x, read, count)
	rt.read_table(x)
	local n = 0
	for _ in x do
		n += 1
	end
	if n ~= #x or (count and n ~= count) then
		rt.bad(x, if count then `a list of {count}` else "a list without gaps")
	end
	local out = table.create(n)
	for i = 1, n do
		out[i] = rt.part(x, i, read)
	end
	return out
end

function rt.read_map(x, read_key, read)
	rt.read_table(x)
	local out = { n = 0, v = {} }
	for key in x do
		out.n += 1
		out.v[read_key(key)] = rt.part(x, key, read)
	end
	return out
end

function rt.read_set(x, read)
	local map = { n = 0, v = {} }
	for _, key in rt.read_list(x, read) do
		if not map.v[key] then
			map.n += 1
			map.v[key] = true
		end
	end
	return { map = map }
end

function rt.write_list(x, write)
	local out = {}
	for key, value in x do
		out[key] = write(value)
	end
	return out
end

function rt.write_set(x)
	local out = {}
	for key in x.map.v do
		table.insert(out, key)
	end
	return out
end

-- An argument from a script in Luau.
function rt.arg(name, x, read)
	local ok, value = try_read(read, x)
	if not ok then
		error(`{name}: {value}`, 3)
	end
	return value
end

function rt.read_or_nil(x, read)
	if x == nil then
		return nil
	end
	local ok, value = try_read(read, x)
	return if ok then value else nil
end

local function result(ok, value)
	return if ok then { tag = "Ok", _0 = value } else { tag = "Err", _0 = tostring(value) }
end

function rt.pcall(f)
	return result(pcall(f))
end

function rt.try(object, method, ...)
	return result(pcall(object[method], object, ...))
end

-- Roblox

function rt.text_keys(x)
	local out = {}
	for key in x do
		if type(key) == "string" then
			table.insert(out, key)
		end
	end
	return out
end

function rt.find(parent, name, class)
	local child = parent:FindFirstChild(name)
	return if child and child:IsA(class) then child else nil
end

function rt.player_of(players, character)
	return if character:IsA("Model") then players:GetPlayerFromCharacter(character) else nil
end

function rt.wait_for(parent, name, class)
	local child = parent:WaitForChild(name)
	if not child:IsA(class) then
		fail(`{child:GetFullName()} is a {child.ClassName}, not a {class}`)
	end
	return child
end

-- `count` says how many arguments make up the data, if it is a tuple.
function rt.receive(source, f, read, count, from_player)
	local function take(player, ...)
		local ok, value = try_read(read, if count then { ... } else (...))
		if not ok then
			local from = if player then ` from {player.Name}` else ""
			warn(`{source:GetFullName()}: dropped bad data{from}: {value}`)
		elseif from_player then
			f(player, value)
		else
			f(value)
		end
	end
	return if from_player then take else function(...)
		take(nil, ...)
	end
end

function rt.respond(source, f, read, count, write, returns, from_player)
	local function take(player, ...)
		local ok, value = try_read(read, if count then { ... } else (...))
		if not ok then
			error(`{source.Name}: bad data: {value}`, 0)
		end
		local answer
		if from_player then
			answer = f(player, value)
		else
			answer = f(value)
		end
		if write then
			answer = write(answer)
		end
		if returns then
			return table.unpack(answer, 1, returns)
		end
		return answer
	end
	return if from_player then take else function(...)
		return take(nil, ...)
	end
end

function rt.answer(read, count, ok, ...)
	if not ok then
		return result(false, (...))
	end
	return result(try_read(read, if count then { ... } else (...)))
end

function rt.load_data(store, key, read)
	local ok, value = pcall(store.GetAsync, store, key)
	if ok and value ~= nil then
		ok, value = try_read(read, value)
	end
	return result(ok, value)
end

function rt.update(store, key, read, write, f)
	local function change(old)
		if old ~= nil then
			local ok, value = try_read(read, old)
			if not ok then
				error(value, 0)
			end
			old = value
		end
		local new = f(old)
		return if new ~= nil and write then write(new) else new
	end
	local ok, value = pcall(store.UpdateAsync, store, key, change)
	if ok and value ~= nil then
		ok, value = try_read(read, value)
	end
	return result(ok, value)
end

function rt.message(topic, f, read)
	return function(message)
		local ok, value = try_read(read, message.Data)
		if ok then
			f(value)
		else
			warn(`{topic}: dropped a bad message: {value}`)
		end
	end
end
