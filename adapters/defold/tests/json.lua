-- json.lua — minimal JSON encoder/decoder for the Defold adapter tests.
--
-- Test-only stand-in for the json module Defold bundles with the engine
-- (require("json")). Covers the subset musterbox.lua relies on: tables,
-- strings, numbers, booleans, null and nested arrays/objects. Lua 5.1-safe.

local json = {}

local function is_array(t)
    local count = 0
    for k in pairs(t) do
        if type(k) ~= "number" then
            return false
        end
        count = count + 1
    end
    return count == #t
end

function json.encode(value, indent)
    local t = type(value)
    if t == "string" then
        return '"' .. value:gsub('["\\]', function(c)
            return '\\' .. c
        end):gsub('\n', '\\n'):gsub('\r', '\\r'):gsub('\t', '\\t') .. '"'
    elseif t == "number" then
        if value ~= value or value == math.huge or value == -math.huge then
            return "null"
        end
        return tostring(value)
    elseif t == "boolean" then
        return tostring(value)
    elseif t == "nil" then
        return "null"
    elseif t == "table" then
        if is_array(value) then
            local parts = {}
            for i = 1, #value do
                parts[i] = json.encode(value[i])
            end
            return "[" .. table.concat(parts, ",") .. "]"
        end
        local parts = {}
        for k, v in pairs(value) do
            parts[#parts + 1] = json.encode(tostring(k)) .. ":" .. json.encode(v)
        end
        return "{" .. table.concat(parts, ",") .. "}"
    end
    return "null"
end

local function skip_ws(s, i)
    while i <= #s and s:sub(i, i):match("%s") do
        i = i + 1
    end
    return i
end

local function parse(s, i)
    i = skip_ws(s, i)
    local c = s:sub(i, i)
    if c == "{" then
        local obj = {}
        i = skip_ws(s, i + 1)
        if s:sub(i, i) == "}" then
            return obj, i + 1
        end
        while true do
            local k, j = parse(s, i)
            if type(k) ~= "string" then
                error("json: expected string key at " .. i)
            end
            j = skip_ws(s, j)
            if s:sub(j, j) ~= ":" then
                error("json: expected ':' at " .. j)
            end
            local v, j2 = parse(s, j + 1)
            obj[k] = v
            j2 = skip_ws(s, j2)
            local sep = s:sub(j2, j2)
            if sep == "}" then
                return obj, j2 + 1
            elseif sep ~= "," then
                error("json: expected ',' or '}' at " .. j2)
            end
            i = j2 + 1
        end
    elseif c == "[" then
        local arr = {}
        i = skip_ws(s, i + 1)
        if s:sub(i, i) == "]" then
            return arr, i + 1
        end
        while true do
            local v, j = parse(s, i)
            arr[#arr + 1] = v
            j = skip_ws(s, j)
            local sep = s:sub(j, j)
            if sep == "]" then
                return arr, j + 1
            elseif sep ~= "," then
                error("json: expected ',' or ']' at " .. j)
            end
            i = j + 1
        end
    elseif c == '"' then
        local acc = {}
        i = i + 1
        while true do
            local ch = s:sub(i, i)
            if ch == '"' then
                return table.concat(acc), i + 1
            elseif ch == "\\" then
                local esc = s:sub(i + 1, i + 1)
                if esc == "n" then
                    acc[#acc + 1] = "\n"
                elseif esc == "r" then
                    acc[#acc + 1] = "\r"
                elseif esc == "t" then
                    acc[#acc + 1] = "\t"
                elseif esc == "u" then
                    local hex = tonumber(s:sub(i + 2, i + 5), 16)
                    acc[#acc + 1] = string.char(math.floor(hex / 256),
                                                hex % 256)
                    i = i + 4
                else
                    acc[#acc + 1] = esc
                end
                i = i + 2
            else
                acc[#acc + 1] = ch
                i = i + 1
            end
        end
    elseif c == "t" and s:sub(i, i + 3) == "true" then
        return true, i + 4
    elseif c == "f" and s:sub(i, i + 4) == "false" then
        return false, i + 5
    elseif c == "n" and s:sub(i, i + 3) == "null" then
        return nil, i + 4
    else
        local j = s:find("[%s,}%]]", i)
        if not j then
            j = #s + 1
        end
        local num = s:sub(i, j - 1)
        local n = tonumber(num)
        if not n then
            error("json: invalid number '" .. num .. "' at " .. i)
        end
        return n, j
    end
end

function json.decode(s)
    if type(s) ~= "string" then
        return nil
    end
    local v = parse(s, 1)
    return v
end

return json
