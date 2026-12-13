local LrDate = import 'LrDate'
local LrPathUtils = import 'LrPathUtils'
local LrTasks = import 'LrTasks'

local Json = require 'Json'

local MetadataHelper = {}

-- Lua 5.1 deterministic 32-bit rolling hash (hex string)
local function hash_string(str)
    local h = 5381
    for i = 1, #str do
        h = (h * 33 + string.byte(str, i)) % 4294967296
    end
    return string.format('%08x', h)
end

local function serialize_sorted(val)
    local tv = type(val)
    if tv == 'table' then
        local keys = {}
        for k, _ in pairs(val) do
            keys[#keys + 1] = k
        end
        table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)
        local parts = {}
        for i = 1, #keys do
            local k = keys[i]
            parts[#parts + 1] = tostring(k) .. '=' .. serialize_sorted(val[k])
        end
        return '{' .. table.concat(parts, ';') .. '}'
    end
    return tostring(val)
end

local function fetch_all_raw(photo)
    local ok, tbl = LrTasks.pcall(function()
        return photo:getRawMetadata()
    end)
    if ok and type(tbl) == 'table' then
        return tbl
    end
    return {}
end

local function fetch_all_fmt(photo)
    local ok, tbl = LrTasks.pcall(function()
        return photo:getFormattedMetadata()
    end)
    if ok and type(tbl) == 'table' then
        return tbl
    end
    return {}
end

local function safe_raw_field(photo, key)
    local ok, val = LrTasks.pcall(function()
        return photo:getRawMetadata(key)
    end)
    if ok then
        return val
    end
    return nil
end

local function non_empty(v)
    if v == nil then
        return nil
    end
    local s = tostring(v)
    if s == '' then
        return nil
    end
    return s
end

local function parse_number(v)
    if type(v) == 'number' then
        return v
    end
    if type(v) == 'string' then
        local norm = v:gsub(',', '.')
        local num = norm:match('([+-]?%d+%.?%d*)')
        if num then
            return tonumber(num)
        end
    end
    return nil
end

local function normalize_color_label(raw)
    if not raw or raw == '' or raw == 'none' or raw == 'grey' then
        return nil
    end
    return tostring(raw)
end

local function build_keyword_path(kw)
    local parts = {}
    local cur = kw
    local depth = 0
    while cur and depth < 32 do
        if type(cur) ~= 'table' or type(cur.getName) ~= 'function' then
            break
        end
        local ok_name, name = LrTasks.pcall(function()
            return cur:getName()
        end)
        if ok_name and type(name) == 'string' and name ~= '' then
            table.insert(parts, 1, name)
        end
        if type(cur.getParent) ~= 'function' then
            break
        end
        local ok_parent, parent = LrTasks.pcall(function()
            return cur:getParent()
        end)
        if not ok_parent then
            break
        end
        cur = parent
        depth = depth + 1
    end
    return table.concat(parts, '|')
end

local function extract_folder_info(raw, fmt)
    local full_path = raw.path or ''
    local norm_full = full_path:gsub('\\', '/')
    local parent = LrPathUtils.parent(norm_full) or ''
    local folder_name = non_empty(fmt.folderName) or LrPathUtils.leafName(parent) or ''

    -- Build clean `YYYY/EventFolder` or parent/leaf path when available
    local year_seg, leaf_seg = parent:match('/(%d%d%d%d)/([^/]+)$')
    local folder_path
    if year_seg and leaf_seg then
        folder_path = year_seg .. '/' .. leaf_seg
    else
        folder_path = folder_name ~= '' and folder_name or 'Uncategorized'
    end

    return folder_path, (folder_name ~= '' and folder_name or folder_path)
end

local function extract_collections(photo)
    local list = {}
    local ok, cols = LrTasks.pcall(function()
        return photo:getContainedCollections()
    end)
    if not ok or type(cols) ~= 'table' then
        return Json.array(list)
    end
    for _, col in ipairs(cols) do
        if type(col) == 'table' and type(col.getName) == 'function' then
            local ok_col, name, is_smart, local_id = LrTasks.pcall(function()
                return col:getName(),
                    type(col.isSmartCollection) == 'function' and col:isSmartCollection() == true,
                    col.localIdentifier
            end)
            if ok_col and type(name) == 'string' and name ~= '' and local_id ~= nil then
                list[#list + 1] = {
                    lrc_id = tostring(local_id),
                    name = name,
                    is_smart = is_smart == true,
                }
            end
        end
    end
    return Json.array(list)
end

local function extract_keywords(raw)
    local list = {}
    local kws = type(raw) == 'table' and raw.keywords or nil
    if type(kws) ~= 'table' then
        return Json.array(list)
    end
    for _, kw in ipairs(kws) do
        local path = build_keyword_path(kw)
        if path ~= '' then
            list[#list + 1] = path
        end
    end
    table.sort(list)
    return Json.array(list)
end

-- O(1) edit fingerprint avoids slow getDevelopSettings() serialization on large AI-masked edits.
function MetadataHelper.computeDevelopHash(photo, exportSettings, raw_opt)
    local last_edit = raw_opt and raw_opt.lastEditTime or safe_raw_field(photo, 'lastEditTime')
    local file_size = raw_opt and raw_opt.fileSize or safe_raw_field(photo, 'fileSize')
    local dims = raw_opt and (raw_opt.croppedDimensions or raw_opt.dimensions)
        or safe_raw_field(photo, 'croppedDimensions')
        or safe_raw_field(photo, 'dimensions')

    local resKey = tostring(exportSettings and exportSettings.resolutionPreset or '3840')
    local qKey = tostring(exportSettings and exportSettings.jpegQuality or 84)
    local csKey = tostring(exportSettings and exportSettings.colorSpace or 'sRGB')

    return hash_string(
        tostring(last_edit or 0)
        .. '|' .. tostring(file_size or 0)
        .. '|' .. serialize_sorted(dims or {})
        .. '|' .. resKey
        .. '|' .. qKey
        .. '|' .. csKey
    )
end

function MetadataHelper.buildIngestMetadataFromTables(photo, exportSettings, raw, fmt)
    -- Use pre-fetched batch tables when provided; otherwise fetch in 2 batch catalog calls.
    raw = type(raw) == 'table' and raw or fetch_all_raw(photo)
    fmt = type(fmt) == 'table' and fmt or fetch_all_fmt(photo)

    local lrc_uuid = raw.uuid or safe_raw_field(photo, 'uuid')
    local lr_date = raw.dateTimeOriginal or raw.dateTimeDigitized
    if type(lr_date) ~= 'number' then
        lr_date = LrDate.currentTime()
    end
    local posix_sec = LrDate.timeToPosixDate(lr_date) or 0
    local captured_at = math.floor(posix_sec * 1000)

    local folder_path, folder_name = extract_folder_info(raw, fmt)
    local collections = extract_collections(photo)
    local keywords = extract_keywords(raw)

    local strip_gps = exportSettings and exportSettings.stripGps == true
    local gps = (not strip_gps) and raw.gps or nil

    local focal_raw = fmt.focalLength
    local aperture_raw = fmt.aperture
    local iso_raw = raw.isoSpeedRating or fmt.isoSpeedRating
    local iso_num = parse_number(iso_raw)

    local filename = non_empty(fmt.fileName)
        or non_empty(LrPathUtils.leafName(raw.path or ''))
        or 'photo.jpg'

    local payload = {
        lrc_uuid = lrc_uuid,
        develop_hash = MetadataHelper.computeDevelopHash(photo, exportSettings, raw),
        meta_hash = nil,
        captured_at = captured_at,
        rating = math.floor(tonumber(raw.rating) or 0),
        pick_flag = math.floor(tonumber(raw.pickStatus) or 0),
        color_label = normalize_color_label(raw.colorNameForLabel),
        folder_path = folder_path,
        folder_name = folder_name,
        collections = collections,
        keywords = keywords,
        camera_make = non_empty(fmt.cameraMake),
        camera_model = non_empty(fmt.cameraModel),
        lens = non_empty(fmt.lens),
        focal_length_mm = parse_number(focal_raw),
        aperture = parse_number(aperture_raw),
        shutter_speed = non_empty(fmt.shutterSpeed),
        iso = iso_num and math.floor(iso_num) or nil,
        gps_lat = gps and tonumber(gps.latitude) or nil,
        gps_lon = gps and tonumber(gps.longitude) or nil,
        location_city = non_empty(fmt.city),
        location_country = non_empty(fmt.country),
        filename = filename,
        title = non_empty(fmt.title),
        caption = non_empty(fmt.caption),
    }

    -- Compute deterministic meta_hash over metadata fields (excluding develop_hash/meta_hash)
    payload.meta_hash = hash_string(Json.encode({
        captured_at = payload.captured_at,
        rating = payload.rating,
        pick_flag = payload.pick_flag,
        color_label = payload.color_label,
        folder_path = payload.folder_path,
        folder_name = payload.folder_name,
        collections = payload.collections,
        keywords = payload.keywords,
        camera_make = payload.camera_make,
        camera_model = payload.camera_model,
        lens = payload.lens,
        focal_length_mm = payload.focal_length_mm,
        aperture = payload.aperture,
        shutter_speed = payload.shutter_speed,
        iso = payload.iso,
        gps_lat = payload.gps_lat,
        gps_lon = payload.gps_lon,
        location_city = payload.location_city,
        location_country = payload.location_country,
        filename = payload.filename,
        title = payload.title,
        caption = payload.caption,
    }))

    return payload
end

function MetadataHelper.buildIngestMetadata(photo, exportSettings)
    return MetadataHelper.buildIngestMetadataFromTables(
        photo,
        exportSettings,
        fetch_all_raw(photo),
        fetch_all_fmt(photo)
    )
end

return MetadataHelper
