local LrHttp = import 'LrHttp'
local LrPathUtils = import 'LrPathUtils'
local LrTasks = import 'LrTasks'

local Json = require 'Json'

local ApiClient = {}

local function trim(str)
    return tostring(str or ''):gsub('^%s+', ''):gsub('%s+$', '')
end

local function normalize_url(url)
    local clean = trim(url):gsub('/+$', '')
    if clean == '' then
        return nil
    end
    if not clean:match('^https?://') then
        clean = 'http://' .. clean
    end
    return clean
end

local function normalize_token(token)
    local clean = trim(token):gsub('[\r\n]+', '')
    clean = clean:gsub('^SYNC_TOKEN=', '')
    clean = clean:gsub('^Bearer%s+', ''):gsub('^bearer%s+', '')
    return trim(clean)
end

local function auth_headers(token, content_type)
    local headers = {
        { field = 'Authorization', value = 'Bearer ' .. normalize_token(token) },
        { field = 'Accept', value = 'application/json' },
    }
    if content_type then
        headers[#headers + 1] = { field = 'Content-Type', value = content_type }
    end
    return headers
end

local function parse_error_message(url, status, body)
    if body and body ~= '' then
        local ok, decoded = pcall(Json.decode, body)
        if ok and type(decoded) == 'table' and decoded.message then
            return string.format('HTTP %s from %s: %s', tostring(status), tostring(url), tostring(decoded.message))
        end
    end
    return string.format('HTTP %s from %s', tostring(status or 'error'), tostring(url))
end

local function format_network_error(url, headers)
    local err = type(headers) == 'table' and headers.error or nil
    if type(err) == 'table' then
        local parts = {}
        if err.errorCode then
            parts[#parts + 1] = tostring(err.errorCode)
        end
        if err.name then
            parts[#parts + 1] = tostring(err.name)
        end
        if err.nativeCode then
            parts[#parts + 1] = 'nativeCode=' .. tostring(err.nativeCode)
        end
        if #parts > 0 then
            return string.format('Network error reaching %s (%s)', tostring(url), table.concat(parts, ': '))
        end
    end
    return string.format(
        'No response from %s (check Server URL, firewall/network, or Sync Token formatting)',
        tostring(url)
    )
end

local function handle_response(url, body, headers)
    if body == nil then
        return nil, nil, nil, format_network_error(url, headers)
    end

    local status = tonumber(type(headers) == 'table' and headers.status or nil)
    if status and status >= 200 and status < 300 then
        local ok, decoded = pcall(Json.decode, body)
        if ok then
            return decoded
        end
        return nil, status, body, string.format('Invalid JSON response from %s (HTTP %d): %s', tostring(url), status, tostring(decoded))
    end

    return nil, status, body, parse_error_message(url, status, body)
end

local function with_retry(fn, opts)
    opts = opts or {}
    local delays = { 0.5, 1.5, 3.0 }
    local max_attempts = opts.max_attempts or (#delays + 1)
    local last_err = nil

    for attempt = 1, max_attempts do
        local ok, res, status, body, err_msg = LrTasks.pcall(fn)
        if ok and res ~= nil then
            return true, res
        end

        if not ok then
            last_err = 'Lua error: ' .. tostring(res or 'unknown error')
        elseif err_msg and err_msg ~= '' then
            last_err = tostring(err_msg)
        elseif status then
            last_err = parse_error_message('server', status, body)
        else
            last_err = 'Empty response from server'
        end

        if status and status >= 400 and status < 500 and status ~= 429 then
            return false, last_err
        end
        if attempt < max_attempts then
            LrTasks.sleep(delays[attempt] or 1.5)
        end
    end
    return false, last_err or 'request failed'
end

function ApiClient.health(serverUrl, syncToken)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/health'
    return with_retry(function()
        local body, headers = LrHttp.get(url, auth_headers(syncToken, nil), 10)
        return handle_response(url, body, headers)
    end, { max_attempts = 1 })
end

function ApiClient.listUuids(serverUrl, syncToken)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/uuids'
    return with_retry(function()
        local body, headers = LrHttp.get(url, auth_headers(syncToken, nil), 30)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.checkManifest(serverUrl, syncToken, items)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/check'
    local payload = Json.encode({ items = Json.array(items) })
    return with_retry(function()
        local body, headers = LrHttp.post(url, payload, auth_headers(syncToken, 'application/json'), 'POST', 30)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.uploadPhoto(serverUrl, syncToken, lrcUuid, metaTable, imagePath)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/photos/' .. tostring(lrcUuid)
    local metaJson = Json.encode(metaTable)
    local leaf = LrPathUtils.leafName(imagePath)
    local content = {
        {
            name = 'metadata',
            value = metaJson,
            contentType = 'application/json',
        },
        {
            name = 'image',
            filePath = imagePath,
            fileName = leaf,
            contentType = 'image/jpeg',
        },
    }
    return with_retry(function()
        local body, headers = LrHttp.postMultipart(url, content, auth_headers(syncToken, nil), 120)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.batchMetadata(serverUrl, syncToken, items)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/metadata/batch'
    local payload = Json.encode({ items = Json.array(items) })
    return with_retry(function()
        local body, headers = LrHttp.post(url, payload, auth_headers(syncToken, 'application/json'), 'POST', 60)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.deletePhotos(serverUrl, syncToken, lrcUuids)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/ingest/deletions'
    local payload = Json.encode({ lrc_uuids = Json.array(lrcUuids) })
    return with_retry(function()
        local body, headers = LrHttp.post(url, payload, auth_headers(syncToken, 'application/json'), 'POST', 30)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.fetchOutbox(serverUrl, syncToken, afterSeq, limit)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = string.format(
        '%s/api/v1/sync/outbox?after_seq=%d&limit=%d',
        base,
        math.floor(afterSeq or 0),
        math.floor(limit or 50)
    )
    return with_retry(function()
        local body, headers = LrHttp.get(url, auth_headers(syncToken, nil), 15)
        return handle_response(url, body, headers)
    end)
end

function ApiClient.ackOutbox(serverUrl, syncToken, seqIds)
    local base = normalize_url(serverUrl)
    if not base then
        return false, 'Server URL is empty.'
    end
    local url = base .. '/api/v1/sync/outbox/ack'
    local payload = Json.encode({ seq_ids = Json.array(seqIds) })
    return with_retry(function()
        local body, headers = LrHttp.post(url, payload, auth_headers(syncToken, 'application/json'), 'POST', 30)
        return handle_response(url, body, headers)
    end)
end

return ApiClient
