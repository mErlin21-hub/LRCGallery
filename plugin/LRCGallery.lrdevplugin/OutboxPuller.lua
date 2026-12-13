local LrApplication = import 'LrApplication'
local LrDialogs = import 'LrDialogs'
local LrPathUtils = import 'LrPathUtils'
local LrTasks = import 'LrTasks'

local ApiClient = require 'ApiClient'

local OutboxPuller = {}

local ALLOWED_COLORS = {
    red = 'red',
    yellow = 'yellow',
    green = 'green',
    blue = 'blue',
    purple = 'purple',
    none = 'none',
}

local function normalize_color_label(raw)
    if raw == nil or raw == '' then
        return 'none'
    end
    local lower = string.lower(tostring(raw))
    return ALLOWED_COLORS[lower]
end

local function describe_item(catalog, item)
    local photo = catalog:findPhotoByUuid(item.lrc_uuid)
    local name = photo and LrPathUtils.leafName(photo:getRawMetadata('path') or item.lrc_uuid)
        or (tostring(item.lrc_uuid) .. ' (missing in catalog)')
    local p = item.payload or {}
    if item.change_type == 'rating' then
        return string.format('%s -> %s Stars', name, tostring(p.rating or 0))
    elseif item.change_type == 'pick_flag' then
        local pf = tonumber(p.pick_flag) or 0
        local lbl = (pf == 1 and 'Pick') or (pf == -1 and 'Reject') or 'Unflagged'
        return string.format('%s -> Flag: %s', name, lbl)
    elseif item.change_type == 'color_label' then
        return string.format('%s -> Label: %s', name, tostring(p.color_label or 'None'))
    elseif item.change_type == 'family_favorite' then
        return string.format('%s -> Family Favorite: %s', name, p.favorite and 'Add' or 'Remove')
    end
    return string.format('%s -> %s', name, tostring(item.change_type))
end

local function apply_batch(catalog, settings, items)
    local ack_ids = {}
    local applied_count = 0
    local skipped_count = 0

    local ok_write, write_err = LrTasks.pcall(function()
        catalog:withWriteAccessDo('LRCGallery Back-Sync', function()
            local fav_collection = nil
            if settings.backSyncFamilyFavorites == true then
                for _, item in ipairs(items) do
                    if item.change_type == 'family_favorite' then
                        fav_collection = catalog:createCollection('LRCGallery — Family Favorites', nil, true)
                        break
                    end
                end
            end

            _G.LRCGALLERY_APPLIED_META = _G.LRCGALLERY_APPLIED_META or {}

            for _, item in ipairs(items) do
                local seq_id = item.seq_id
                local uuid = item.lrc_uuid
                local photo = uuid and catalog:findPhotoByUuid(uuid) or nil

                if not photo then
                    -- Photo no longer in catalog; acknowledge safely so queue never stalls
                    skipped_count = skipped_count + 1
                    ack_ids[#ack_ids + 1] = seq_id
                else
                    local p = item.payload or {}
                    if item.change_type == 'rating' and settings.backSyncRatings == true then
                        local r = math.floor(tonumber(p.rating) or 0)
                        if r >= 0 and r <= 5 then
                            if r == 0 then
                                photo:setRawMetadata('rating', nil)
                            else
                                photo:setRawMetadata('rating', r)
                            end
                            _G.LRCGALLERY_APPLIED_META[uuid] = os.time()
                            applied_count = applied_count + 1
                        else
                            skipped_count = skipped_count + 1
                        end
                    elseif item.change_type == 'pick_flag' and settings.backSyncFlags == true then
                        local pf = math.floor(tonumber(p.pick_flag) or 0)
                        if pf == -1 or pf == 0 or pf == 1 then
                            photo:setRawMetadata('pickStatus', pf)
                            _G.LRCGALLERY_APPLIED_META[uuid] = os.time()
                            applied_count = applied_count + 1
                        else
                            skipped_count = skipped_count + 1
                        end
                    elseif item.change_type == 'color_label' and settings.backSyncRatings == true then
                        local lbl = normalize_color_label(p.color_label)
                        if lbl then
                            photo:setRawMetadata('colorNameForLabel', lbl)
                            _G.LRCGALLERY_APPLIED_META[uuid] = os.time()
                            applied_count = applied_count + 1
                        else
                            skipped_count = skipped_count + 1
                        end
                    elseif item.change_type == 'family_favorite' and settings.backSyncFamilyFavorites == true and fav_collection then
                        if p.favorite == true then
                            fav_collection:addPhotos({ photo })
                        else
                            fav_collection:removePhotos({ photo })
                        end
                        _G.LRCGALLERY_APPLIED_META[uuid] = os.time()
                        applied_count = applied_count + 1
                    else
                        -- Field disabled in plugin preferences; leave untouched & ack safely
                        skipped_count = skipped_count + 1
                    end

                    ack_ids[#ack_ids + 1] = seq_id
                end
            end
        end, { timeout = 5 })
    end)

    return ok_write, write_err, applied_count, skipped_count, ack_ids
end

function OutboxPuller.pullForService(catalog, settings, opts)
    opts = opts or {}
    local dryRun = opts.dryRun == true
    local maxBatches = opts.maxBatches or (dryRun and 1 or 20)
    local onProgress = opts.onProgress

    if settings.enableBackSync ~= true then
        return {
            applied = 0,
            skipped = 0,
            plugin_disabled = true,
            server_disabled = false,
            preview_lines = {},
            err = nil,
        }
    end

    local applied_total = 0
    local skipped_total = 0
    local server_disabled = false
    local preview_lines = {}

    for _ = 1, maxBatches do
        local ok, res = ApiClient.fetchOutbox(settings.serverUrl, settings.syncToken, 0, 50)
        if not ok or type(res) ~= 'table' then
            return {
                applied = applied_total,
                skipped = skipped_total,
                plugin_disabled = false,
                server_disabled = server_disabled,
                preview_lines = preview_lines,
                err = tostring(res),
            }
        end

        if res.back_sync_enabled ~= true then
            server_disabled = true
            break
        end

        local items = res.items or {}
        if #items == 0 then
            break
        end

        if dryRun then
            for i, item in ipairs(items) do
                if i <= 20 then
                    preview_lines[#preview_lines + 1] = describe_item(catalog, item)
                end
            end
            if #items > 20 then
                preview_lines[#preview_lines + 1] = string.format('...and %d more in queue', #items - 20)
            end
            break
        else
            local ok_w, write_err, applied, skipped, ack_ids = apply_batch(catalog, settings, items)
            if not ok_w then
                return {
                    applied = applied_total,
                    skipped = skipped_total,
                    plugin_disabled = false,
                    server_disabled = false,
                    preview_lines = preview_lines,
                    err = tostring(write_err),
                }
            end

            applied_total = applied_total + applied
            skipped_total = skipped_total + skipped

            if #ack_ids > 0 then
                local ack_ok, ack_err = ApiClient.ackOutbox(settings.serverUrl, settings.syncToken, ack_ids)
                if not ack_ok then
                    return {
                        applied = applied_total,
                        skipped = skipped_total,
                        plugin_disabled = false,
                        server_disabled = false,
                        preview_lines = preview_lines,
                        err = tostring(ack_err),
                    }
                end
            else
                break
            end

            if type(onProgress) == 'function' then
                onProgress(applied_total)
            end
        end
    end

    return {
        applied = applied_total,
        skipped = skipped_total,
        plugin_disabled = false,
        server_disabled = server_disabled,
        preview_lines = preview_lines,
        err = nil,
    }
end

function OutboxPuller.runForAllServices(opts)
    opts = opts or {}
    local dryRun = opts.dryRun == true
    local silent = opts.silent == true
    local autoOnly = opts.autoOnly == true

    if _G.LRCGALLERY_PAUSED == true then
        if not silent then
            LrDialogs.showBezel('LRCGallery Sync is Paused', 2.0)
        end
        return
    end

    local catalog = LrApplication.activeCatalog()
    local services = catalog:getPublishServices(_PLUGIN.id) or {}
    if #services == 0 then
        if not silent then
            LrDialogs.message('LRCGallery', 'No LRCGallery Publish Service configured yet.', 'info')
        end
        return
    end

    local any_plugin_enabled = false
    local server_disabled_notice = false
    local preview_lines = {}
    local total_applied = 0
    local total_skipped = 0

    for _, service in ipairs(services) do
        local settings = service:getPublishSettings() or {}
        local auto_ok = (not autoOnly) or (settings.autoBackSync == true)

        if auto_ok then
            local res = OutboxPuller.pullForService(catalog, settings, { dryRun = dryRun })
            if not res.plugin_disabled then
                any_plugin_enabled = true
                if res.err then
                    if not silent then
                        LrDialogs.message('LRCGallery Back-Sync Error', tostring(res.err), 'warning')
                        return
                    end
                elseif res.server_disabled then
                    server_disabled_notice = true
                else
                    total_applied = total_applied + (res.applied or 0)
                    total_skipped = total_skipped + (res.skipped or 0)
                    for _, line in ipairs(res.preview_lines or {}) do
                        preview_lines[#preview_lines + 1] = line
                    end
                end
            end
        end
    end

    if silent then
        return
    end

    if not any_plugin_enabled then
        LrDialogs.message(
            'LRCGallery Back-Sync is Off',
            'Back-sync is currently disabled in your LRCGallery Publish Service settings.\nEnable "Allow pulling ratings & favorites back into this catalog" in Publishing Manager to use this.',
            'info'
        )
        return
    end

    if server_disabled_notice then
        LrDialogs.message(
            'Server Back-Sync Kill Switch is OFF',
            'Your NAS server currently has Back-Sync turned OFF.\nTurn it ON in the LRCGallery Web Admin panel before pulling changes.',
            'info'
        )
        return
    end

    if dryRun then
        if #preview_lines == 0 then
            LrDialogs.message('LRCGallery Dry Run', 'No pending back-sync changes on the server.', 'info')
        else
            LrDialogs.message(
                'LRCGallery Pending Back-Sync Preview (Dry Run)',
                'No changes were written to your catalog:\n\n' .. table.concat(preview_lines, '\n'),
                'info'
            )
        end
    else
        LrDialogs.message(
            'LRCGallery Back-Sync Complete',
            string.format('Applied %d change(s) to catalog (%d skipped).', total_applied, total_skipped),
            'info'
        )
    end
end

return OutboxPuller
