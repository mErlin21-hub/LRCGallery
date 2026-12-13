-- Pure Lua 5.1 JSON encoder/decoder for Lightroom Classic SDK

local Json = {}

local array_mt = { __is_array = true }

function Json.array(tbl)
    local t = tbl or {}
    setmetatable(t, array_mt)
    return t
end

local escape_map = {
    ['"'] = '\\"',
    ['\\'] = '\\\\',
    ['\b'] = '\\b',
    ['\f'] = '\\f',
    ['\n'] = '\\n',
    ['\r'] = '\\r',
    ['\t'] = '\\t',
}

local function escape_str(s)
    local out = s:gsub('[%z\1-\31\\"]', function(c)
        return escape_map[c] or string.format('\\u%04x', string.byte(c))
    end)
    return '"' .. out .. '"'
end

local function is_array(t)
    local mt = getmetatable(t)
    if mt and mt.__is_array then
        return true
    end
    local count = 0
    local max_idx = 0
    for k, _ in pairs(t) do
        if type(k) ~= 'number' or k <= 0 or math.floor(k) ~= k then
            return false
        end
        count = count + 1
        if k > max_idx then
            max_idx = k
        end
    end
    return count > 0 and count == max_idx
end

function Json.encode(val)
    local tv = type(val)
    if val == nil then
        return 'null'
    elseif tv == 'boolean' then
        return val and 'true' or 'false'
    elseif tv == 'number' then
        if val ~= val or val == math.huge or val == -math.huge then
            return 'null'
        end
        if math.floor(val) == val and math.abs(val) < 9e15 then
            return string.format('%.0f', val)
        end
        return tostring(val)
    elseif tv == 'string' then
        return escape_str(val)
    elseif tv == 'table' then
        local parts = {}
        if is_array(val) then
            for i = 1, #val do
                parts[#parts + 1] = Json.encode(val[i])
            end
            return '[' .. table.concat(parts, ',') .. ']'
        else
            local keys = {}
            for k, _ in pairs(val) do
                if type(k) == 'string' then
                    keys[#keys + 1] = k
                end
            end
            table.sort(keys)
            for i = 1, #keys do
                local k = keys[i]
                local v = val[k]
                if v ~= nil then
                    parts[#parts + 1] = escape_str(k) .. ':' .. Json.encode(v)
                end
            end
            return '{' .. table.concat(parts, ',') .. '}'
        end
    end
    return 'null'
end

local function skip_ws(str, idx)
    local _, next_i = str:find('^[ \t\r\n]*', idx)
    return (next_i or idx - 1) + 1
end

local parse_value

local function parse_string(str, idx)
    idx = idx + 1
    local chunks = {}
    local len = #str
    while idx <= len do
        local c = str:sub(idx, idx)
        if c == '"' then
            return table.concat(chunks), idx + 1
        elseif c == '\\' then
            local esc = str:sub(idx + 1, idx + 1)
            if esc == '"' or esc == '\\' or esc == '/' then
                chunks[#chunks + 1] = esc
                idx = idx + 2
            elseif esc == 'b' then
                chunks[#chunks + 1] = '\b'; idx = idx + 2
            elseif esc == 'f' then
                chunks[#chunks + 1] = '\f'; idx = idx + 2
            elseif esc == 'n' then
                chunks[#chunks + 1] = '\n'; idx = idx + 2
            elseif esc == 'r' then
                chunks[#chunks + 1] = '\r'; idx = idx + 2
            elseif esc == 't' then
                chunks[#chunks + 1] = '\t'; idx = idx + 2
            elseif esc == 'u' then
                local hex = str:sub(idx + 2, idx + 5)
                local code = tonumber(hex, 16) or 63
                if code < 128 then
                    chunks[#chunks + 1] = string.char(code)
                elseif code < 2048 then
                    chunks[#chunks + 1] = string.char(192 + math.floor(code / 64), 128 + (code % 64))
                else
                    chunks[#chunks + 1] = string.char(
                        224 + math.floor(code / 4096),
                        128 + (math.floor(code / 64) % 64),
                        128 + (code % 64)
                    )
                end
                idx = idx + 6
            else
                chunks[#chunks + 1] = esc
                idx = idx + 2
            end
        else
            chunks[#chunks + 1] = c
            idx = idx + 1
        end
    end
    error('unterminated JSON string')
end

local function parse_number(str, idx)
    local s, e = str:find('^-?%d+%.?%d*[eE]?[+-]?%d*', idx)
    if not s then
        error('invalid JSON number at ' .. tostring(idx))
    end
    return tonumber(str:sub(s, e)), e + 1
end

local function parse_array(str, idx)
    idx = skip_ws(str, idx + 1)
    local arr = {}
    if str:sub(idx, idx) == ']' then
        return arr, idx + 1
    end
    while true do
        local v
        v, idx = parse_value(str, idx)
        arr[#arr + 1] = v
        idx = skip_ws(str, idx)
        local c = str:sub(idx, idx)
        if c == ']' then
            return arr, idx + 1
        elseif c == ',' then
            idx = skip_ws(str, idx + 1)
        else
            error('expected , or ] in JSON array at ' .. tostring(idx))
        end
    end
end

local function parse_object(str, idx)
    idx = skip_ws(str, idx + 1)
    local obj = {}
    if str:sub(idx, idx) == '}' then
        return obj, idx + 1
    end
    while true do
        local key
        key, idx = parse_string(str, idx)
        idx = skip_ws(str, idx)
        if str:sub(idx, idx) ~= ':' then
            error('expected : in JSON object at ' .. tostring(idx))
        end
        idx = skip_ws(str, idx + 1)
        local val
        val, idx = parse_value(str, idx)
        obj[key] = val
        idx = skip_ws(str, idx)
        local c = str:sub(idx, idx)
        if c == '}' then
            return obj, idx + 1
        elseif c == ',' then
            idx = skip_ws(str, idx + 1)
        else
            error('expected , or } in JSON object at ' .. tostring(idx))
        end
    end
end

parse_value = function(str, idx)
    idx = skip_ws(str, idx)
    local c = str:sub(idx, idx)
    if c == '"' then
        return parse_string(str, idx)
    elseif c == '{' then
        return parse_object(str, idx)
    elseif c == '[' then
        return parse_array(str, idx)
    elseif c == 't' and str:sub(idx, idx + 3) == 'true' then
        return true, idx + 4
    elseif c == 'f' and str:sub(idx, idx + 4) == 'false' then
        return false, idx + 5
    elseif c == 'n' and str:sub(idx, idx + 3) == 'null' then
        return nil, idx + 4
    else
        return parse_number(str, idx)
    end
end

function Json.decode(str)
    if not str or str == '' then
        return nil
    end
    local val, _ = parse_value(str, 1)
    return val
end

return Json
