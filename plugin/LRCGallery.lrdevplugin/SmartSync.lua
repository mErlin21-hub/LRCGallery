local LrApplication = import 'LrApplication'
local LrBinding = import 'LrBinding'
local LrDate = import 'LrDate'
local LrDialogs = import 'LrDialogs'
local LrExportSession = import 'LrExportSession'
local LrFileUtils = import 'LrFileUtils'
local LrFunctionContext = import 'LrFunctionContext'
local LrPathUtils = import 'LrPathUtils'
local LrProgressScope = import 'LrProgressScope'
local LrTasks = import 'LrTasks'
local LrView = import 'LrView'

local ApiClient = require 'ApiClient'
local MetadataHelper = require 'MetadataHelper'
local OutboxPuller = require 'OutboxPuller'

local bind = LrView.bind

local RAW_SCAN_KEYS = {
    'uuid',
    'fileFormat',
    'pickStatus',
    'dateTimeOriginal',
    'lastEditTime',
    'fileSize',
    'croppedDimensions',
    'dimensions',
}

local RAW_META_KEYS = {
    'uuid',
    'fileFormat',
    'pickStatus',
    'dateTimeOriginal',
    'dateTimeDigitized',
    'lastEditTime',
    'fileSize',
    'croppedDimensions',
    'dimensions',
    'rating',
    'colorNameForLabel',
    'path',
    'gps',
    'isoSpeedRating',
    'keywords',
}

local FMT_META_KEYS = {
    'folderName',
    'fileName',
    'cameraMake',
    'cameraModel',
    'lens',
    'focalLength',
    'aperture',
    'shutterSpeed',
    'isoSpeedRating',
    'city',
    'country',
    'title',
    'caption',
}

local function log_error(msg)
    local path = LrPathUtils.child(LrPathUtils.getStandardFilePath('temp'), 'lrcgallery-smartsync.log')
    local f = io.open(path, 'a')
    if f then
        f:write(os.date('%Y-%m-%d %H:%M:%S ') .. tostring(msg) .. '\n')
        f:close()
    end
end

local function resolve_long_edge(props)
    local preset = props.resolutionPreset or '3840'
    if preset == 'original' then
        return nil
    elseif preset == 'custom' then
        local val = tonumber(props.customLongEdge) or 3840
        return math.max(480, math.min(16384, math.floor(val)))
    else
        return tonumber(preset) or 3840
    end
end

local function build_export_settings(serviceSettings, destDir)
    local settings = {
        LR_exportServiceProvider = 'com.adobe.ag.export.file',
        LR_exportServiceProviderTitle = 'Hard Drive',
        LR_export_destinationType = 'specificFolder',
        LR_export_destinationPathPrefix = destDir,
        LR_export_useSubfolder = false,
        LR_collisionHandling = 'rename',
        LR_format = 'JPEG',
        LR_jpeg_quality = math.max(0.6, math.min(1.0, (tonumber(serviceSettings.jpegQuality) or 84) / 100.0)),
        LR_export_colorSpace = (serviceSettings.colorSpace == 'DisplayP3') and 'DisplayP3' or 'sRGB',
        LR_includeVideoFiles = false,
        LR_removeLocationMetadata = (serviceSettings.stripGps == true),
        LR_metadata_keywordOptions = 'lightroomHierarchical',
        LR_embeddedMetadataOption = 'all',
    }

    local longEdge = resolve_long_edge(serviceSettings)
    if longEdge then
        settings.LR_size_doConstrain = true
        settings.LR_size_resizeType = 'longEdge'
        settings.LR_size_units = 'pixels'
        settings.LR_size_maxWidth = longEdge
        settings.LR_size_maxHeight = longEdge
        settings.LR_size_doNotEnlarge = true
    else
        settings.LR_size_doConstrain = false
    end

    return settings
end

local function batch_get_raw_map(catalog, photos, keys)
    local ok, map = LrTasks.pcall(function()
        return catalog:batchGetRawMetadata(photos, keys)
    end)
    if ok and type(map) == 'table' then
        return map
    end
    local out = {}
    for _, p in ipairs(photos) do
        local row = {}
        for _, k in ipairs(keys) do
            local ok_k, v = LrTasks.pcall(function()
                return p:getRawMetadata(k)
            end)
            if ok_k then
                row[k] = v
            end
        end
        out[p] = row
    end
    return out
end

local function batch_get_fmt_map(catalog, photos, keys)
    local ok, map = LrTasks.pcall(function()
        return catalog:batchGetFormattedMetadata(photos, keys)
    end)
    if ok and type(map) == 'table' then
        return map
    end
    local out = {}
    for _, p in ipairs(photos) do
        local row = {}
        for _, k in ipairs(keys) do
            local ok_k, v = LrTasks.pcall(function()
                return p:getFormattedMetadata(k)
            end)
            if ok_k then
                row[k] = v
            end
        end
        out[p] = row
    end
    return out
end

local function scan_raw_in_chunks(catalog, photos, keys, progress, label)
    local result = {}
    local total = #photos
    local step = 4000

    for start_idx = 1, total, step do
        if progress:isCanceled() then
            return nil, true
        end
        local end_idx = math.min(total, start_idx + step - 1)
        local slice = {}
        for i = start_idx, end_idx do
            slice[#slice + 1] = photos[i]
        end

        local chunk_map = batch_get_raw_map(catalog, slice, keys)
        for _, p in ipairs(slice) do
            result[p] = chunk_map[p] or {}
        end

        progress:setCaption(string.format('%s: %d / %d', label, end_idx, total))
        LrTasks.yield()
    end

    return result, false
end

local function show_config_dialog(context, defaults, hasSelection)
    local f = LrView.osFactory()
    local props = LrBinding.makePropertyTable(context)
    props.scope = 'recent_30d'
    props.pullBackSync = defaults.pullBackSync == true
    props.syncUploads = true
    props.syncMetadata = true
    props.pruneDeleted = true
    props.chunkSize = 100
    props.concurrency = defaults.concurrency or 6

    local scope_items = {
        { title = 'Recently Modified (Last 7 Days)', value = 'recent_7d' },
        { title = 'Recently Modified (Last 30 Days)', value = 'recent_30d' },
        { title = 'Entire Catalog (excluding Videos & Rejects)', value = 'catalog_no_rejects' },
        { title = 'Entire Catalog (all non-Video photos)', value = 'catalog_all' },
    }
    if hasSelection then
        table.insert(scope_items, 3, { title = 'Currently Selected Photos', value = 'selected' })
    end

    local contents = f:column {
        bind_to_object = props,
        spacing = f:control_spacing(),
        f:static_text {
            title = 'Pulls pending web ratings/flags first, then checks your catalog against the server manifest.\nUploads new or Develop-edited photos in chunks, and syncs metadata without rendering.',
            width_in_chars = 60,
            height_in_lines = 2,
        },
        f:row {
            f:static_text { title = 'Scope:', width = LrView.share 'ss_lbl' },
            f:popup_menu {
                value = bind 'scope',
                items = scope_items,
            },
        },
        f:row {
            f:static_text { title = 'Actions:', width = LrView.share 'ss_lbl' },
            f:checkbox {
                title = 'Pull pending web ratings, flags & favorites first',
                value = bind 'pullBackSync',
            },
        },
        f:row {
            f:static_text { title = '', width = LrView.share 'ss_lbl' },
            f:checkbox {
                title = 'Upload new & Develop-edited photos (auto-chunked)',
                value = bind 'syncUploads',
            },
        },
        f:row {
            f:static_text { title = '', width = LrView.share 'ss_lbl' },
            f:checkbox {
                title = 'Sync metadata edits without rendering (stars, flags, titles, folders, tags)',
                value = bind 'syncMetadata',
            },
        },
        f:row {
            f:static_text { title = '', width = LrView.share 'ss_lbl' },
            f:checkbox {
                title = 'Prune deleted & rejected photos from server (asks confirm; skipped for Selected)',
                value = bind 'pruneDeleted',
            },
        },
        f:row {
            f:static_text { title = 'Chunk Size:', width = LrView.share 'ss_lbl' },
            f:popup_menu {
                value = bind 'chunkSize',
                items = {
                    { title = '50 photos per chunk', value = 50 },
                    { title = '100 photos per chunk (Fastest overlap, Recommended)', value = 100 },
                    { title = '200 photos per chunk', value = 200 },
                    { title = '300 photos per chunk', value = 300 },
                    { title = '500 photos per chunk', value = 500 },
                },
            },
        },
        f:row {
            f:static_text { title = 'Upload Workers:', width = LrView.share 'ss_lbl' },
            f:popup_menu {
                value = bind 'concurrency',
                items = {
                    { title = '2 parallel uploads', value = 2 },
                    { title = '3 parallel uploads', value = 3 },
                    { title = '4 parallel uploads', value = 4 },
                    { title = '6 parallel uploads (Fastest, Recommended)', value = 6 },
                    { title = '8 parallel uploads', value = 8 },
                },
            },
        },
    }

    local res = LrDialogs.presentModalDialog {
        title = 'LRCGallery: Sync Now (Push & Pull)',
        contents = contents,
        actionVerb = 'Start Sync',
    }
    if res ~= 'ok' then
        return nil
    end

    return {
        scope = props.scope,
        pullBackSync = props.pullBackSync == true,
        syncUploads = props.syncUploads == true,
        syncMetadata = props.syncMetadata == true,
        pruneDeleted = props.pruneDeleted == true,
        chunkSize = tonumber(props.chunkSize) or 100,
        concurrency = tonumber(props.concurrency) or 6,
    }
end

LrFunctionContext.postAsyncTaskWithContext('LRCGallerySmartSync', function(context)
    local run_ok, run_err = LrTasks.pcall(function()
        if _G.LRCGALLERY_PAUSED == true then
            LrDialogs.showBezel('LRCGallery Sync is Paused (resume from Library menu)', 3.0)
            return
        end

        local catalog = LrApplication.activeCatalog()
        local services = catalog:getPublishServices(_PLUGIN.id) or {}
        if #services == 0 then
            LrDialogs.message(
                'LRCGallery Setup Required',
                'No LRCGallery Publish Service is configured yet.\nSet up Server URL & Sync Token in Publish Services first.',
                'info'
            )
            return
        end

        local serviceSettings = services[1]:getPublishSettings() or {}
        local serverUrl = serviceSettings.serverUrl
        local syncToken = serviceSettings.syncToken
        if not serverUrl or tostring(serverUrl):gsub('%s+', '') == '' then
            LrDialogs.message(
                'LRCGallery Setup Required',
                'Server URL is empty in your LRCGallery Publish Service settings.',
                'warning'
            )
            return
        end

        local ok_health, health_res = ApiClient.health(serverUrl, syncToken)
        if not ok_health then
            LrDialogs.message('LRCGallery Server Unreachable', tostring(health_res), 'critical')
            return
        end

        local selected = catalog:getTargetPhotos() or {}
        local opts = show_config_dialog(context, {
            pullBackSync = (serviceSettings.enableBackSync == true),
            concurrency = math.max(6, math.min(8, math.floor(tonumber(serviceSettings.uploadConcurrency) or 6))),
        }, #selected > 1)
        if not opts then
            return
        end

        if not opts.pullBackSync and not opts.syncUploads and not opts.syncMetadata and not opts.pruneDeleted then
            LrDialogs.message('LRCGallery Sync', 'No sync actions selected.', 'info')
            return
        end

        local is_entire_catalog = (opts.scope == 'catalog_no_rejects' or opts.scope == 'catalog_all')
        local can_prune = (opts.scope ~= 'selected')
        if opts.pruneDeleted and not can_prune then
            LrDialogs.message(
                'Deletion Prune Skipped',
                'Prune deleted photos does not run when Scope is Currently Selected Photos.',
                'info'
            )
            opts.pruneDeleted = false
        end

        local sessionGuard = _G.LRCGALLERY_SESSION_ID
        local progress = LrProgressScope {
            title = 'LRCGallery: Sync Now (Push & Pull)',
        }
        progress:setCancelable(true)

        local function is_stopped()
            return progress:isCanceled()
                or _G.LRCGALLERY_PAUSED == true
                or _G.LRCGALLERY_SESSION_ID ~= sessionGuard
        end

        -- Phase 0: Pull pending web ratings, flags & favorites FIRST so web edits are never overwritten
        local pulled_count = 0
        local pull_status_note = nil
        if opts.pullBackSync and not is_stopped() then
            progress:setCaption('Pulling pending ratings, flags & favorites from server...')
            local pull_res = OutboxPuller.pullForService(catalog, serviceSettings, {
                onProgress = function(n)
                    progress:setCaption(string.format('Pulled %d rating/flag change(s) from server...', n))
                end,
            })
            pulled_count = pull_res.applied or 0
            if pull_res.err then
                log_error('SmartSync pull error: ' .. tostring(pull_res.err))
                pull_status_note = 'Pull error: ' .. tostring(pull_res.err)
            elseif pull_res.plugin_disabled then
                pull_status_note = 'Pull skipped (enable Back-Sync in Publish Service settings)'
            elseif pull_res.server_disabled then
                pull_status_note = 'Pull skipped (server Back-Sync switch is OFF)'
            end
        end

        if not opts.syncUploads and not opts.syncMetadata and not opts.pruneDeleted then
            progress:done()
            local note_suffix = pull_status_note and ('\n' .. pull_status_note) or ''
            LrDialogs.message(
                'LRCGallery Sync Complete',
                string.format('Pulled from web (ratings/flags/favorites): %d%s', pulled_count, note_suffix),
                pull_status_note and 'warning' or 'info'
            )
            return
        end

        local raw_candidates
        if opts.scope == 'selected' then
            raw_candidates = selected
        else
            progress:setCaption('Reading catalog photo list...')
            raw_candidates = catalog:getAllPhotos() or {}
        end

        if #raw_candidates == 0 then
            progress:done()
            LrDialogs.message('LRCGallery Smart Sync', 'No photos found for the selected scope.', 'info')
            return
        end

        -- Fast scan using RAW_SCAN_KEYS so Last 7/30 Days filters out older photos before reading full metadata
        local scan_keys = (opts.syncMetadata and is_entire_catalog == false and opts.scope == 'selected')
            and RAW_META_KEYS
            or RAW_SCAN_KEYS
        local scan_map, scan_canceled = scan_raw_in_chunks(catalog, raw_candidates, scan_keys, progress, 'Scanning catalog')
        if scan_canceled or not scan_map then
            progress:done()
            return
        end

        local now_lr = LrDate.currentTime()
        local cutoff_sec = nil
        if opts.scope == 'recent_7d' then
            cutoff_sec = now_lr - (7 * 86400)
        elseif opts.scope == 'recent_30d' then
            cutoff_sec = now_lr - (30 * 86400)
        end

        local exclude_rejects = (opts.scope ~= 'catalog_all' and opts.scope ~= 'selected')
        local kept_uuid_set = {}
        local candidates = {}

        for _, p in ipairs(raw_candidates) do
            local m = scan_map[p] or {}
            local fmt = m.fileFormat
            local pf = tonumber(m.pickStatus) or 0
            local uuid = m.uuid
            if fmt ~= 'VIDEO' and uuid and uuid ~= '' then
                if not (exclude_rejects and pf == -1) then
                    kept_uuid_set[uuid] = true
                    local dt = type(m.dateTimeOriginal) == 'number' and m.dateTimeOriginal or 0
                    local last_edit = type(m.lastEditTime) == 'number' and m.lastEditTime or 0
                    local recent_ts = math.max(dt, last_edit)
                    if (not cutoff_sec) or recent_ts >= cutoff_sec then
                        candidates[#candidates + 1] = {
                            photo = p,
                            uuid = uuid,
                            captured = dt,
                            scan_raw = m,
                        }
                    end
                end
            end
        end

        table.sort(candidates, function(a, b)
            return a.captured > b.captured
        end)

        -- Phase 1: Manifest check against DS918+
        local upload_photos = {}
        local meta_update_payloads = {}
        local up_to_date_count = 0

        if opts.syncUploads or opts.syncMetadata then
            local check_batch_size = 1000
            local total_c = #candidates

            for start_idx = 1, total_c, check_batch_size do
                if is_stopped() then
                    progress:done()
                    return
                end
                local end_idx = math.min(total_c, start_idx + check_batch_size - 1)
                local slice_photos = {}
                for i = start_idx, end_idx do
                    slice_photos[#slice_photos + 1] = candidates[i].photo
                end

                local raw_map = {}
                local fmt_map = {}
                if opts.syncMetadata then
                    raw_map = batch_get_raw_map(catalog, slice_photos, RAW_META_KEYS)
                    fmt_map = batch_get_fmt_map(catalog, slice_photos, FMT_META_KEYS)
                end

                local batch = {}
                local built_meta_by_uuid = {}
                for i = start_idx, end_idx do
                    local c = candidates[i]
                    local item = { lrc_uuid = c.uuid }
                    if opts.syncUploads then
                        item.develop_hash = MetadataHelper.computeDevelopHash(c.photo, serviceSettings, c.scan_raw)
                    end
                    if opts.syncMetadata then
                        local meta = MetadataHelper.buildIngestMetadataFromTables(
                            c.photo,
                            serviceSettings,
                            raw_map[c.photo] or c.scan_raw,
                            fmt_map[c.photo] or {}
                        )
                        item.meta_hash = meta.meta_hash
                        if not opts.syncUploads and item.develop_hash == nil then
                            item.develop_hash = nil
                        end
                        built_meta_by_uuid[c.uuid] = meta
                    end
                    batch[#batch + 1] = item
                end

                local ok_chk, chk_res = ApiClient.checkManifest(serverUrl, syncToken, batch)
                if not ok_chk or type(chk_res) ~= 'table' then
                    progress:done()
                    LrDialogs.message('LRCGallery Manifest Check Failed', tostring(chk_res or 'network error'), 'critical')
                    return
                end

                local upload_set = {}
                for _, u in ipairs(chk_res.need_upload or {}) do
                    upload_set[u] = true
                end
                local meta_set = {}
                for _, u in ipairs(chk_res.need_metadata or {}) do
                    meta_set[u] = true
                end

                for i = start_idx, end_idx do
                    local c = candidates[i]
                    if opts.syncUploads and upload_set[c.uuid] then
                        upload_photos[#upload_photos + 1] = c.photo
                    elseif opts.syncMetadata and meta_set[c.uuid] then
                        local payload = built_meta_by_uuid[c.uuid]
                        if payload then
                            meta_update_payloads[#meta_update_payloads + 1] = payload
                        end
                    else
                        up_to_date_count = up_to_date_count + 1
                    end
                end

                progress:setPortionComplete(end_idx, math.max(total_c, 1))
                progress:setCaption(string.format(
                    'Comparing %d / %d (%d to upload, %d metadata-only, %d current)',
                    end_idx,
                    total_c,
                    #upload_photos,
                    #meta_update_payloads,
                    up_to_date_count
                ))
            end
        end

        -- Phase 2: Zero-render batch metadata updates
        local meta_updated = 0
        local meta_failed = 0
        if opts.syncMetadata and #meta_update_payloads > 0 and not is_stopped() then
            local total_m = #meta_update_payloads
            progress:setPortionComplete(0, total_m)
            for start_idx = 1, total_m, 500 do
                if is_stopped() then
                    break
                end
                local end_idx = math.min(total_m, start_idx + 499)
                local batch = {}
                for i = start_idx, end_idx do
                    batch[#batch + 1] = meta_update_payloads[i]
                end
                local ok_m, res_m = ApiClient.batchMetadata(serverUrl, syncToken, batch)
                if ok_m and type(res_m) == 'table' then
                    meta_updated = meta_updated + (tonumber(res_m.updated) or 0)
                else
                    meta_failed = meta_failed + #batch
                end
                progress:setPortionComplete(end_idx, total_m)
                progress:setCaption(string.format('Synced metadata %d / %d (no pixel render)...', end_idx, total_m))
            end
        end

        -- Phase 3: Auto-chunked render & concurrent upload for new / Develop-edited photos
        local uploaded = 0
        local upload_failed = 0
        local canceled = is_stopped()

        if opts.syncUploads and #upload_photos > 0 and not canceled then
            local total_u = #upload_photos
            local chunk_size = math.max(50, opts.chunkSize)
            local total_chunks = math.ceil(total_u / chunk_size)
            local concurrency = math.max(1, math.min(8, opts.concurrency))
            local run_id = tostring(math.floor(LrDate.currentTime()))
            local temp_root = LrPathUtils.getStandardFilePath('temp')
            local active_chunk_uploads = 0

            progress:setPortionComplete(0, total_u)

            for chunk_idx = 1, total_chunks do
                if is_stopped() then
                    canceled = true
                    break
                end

                local start_i = (chunk_idx - 1) * chunk_size + 1
                local end_i = math.min(total_u, chunk_idx * chunk_size)
                local chunk_photos = {}
                for i = start_i, end_i do
                    chunk_photos[#chunk_photos + 1] = upload_photos[i]
                end

                local raw_map = batch_get_raw_map(catalog, chunk_photos, RAW_META_KEYS)
                local fmt_map = batch_get_fmt_map(catalog, chunk_photos, FMT_META_KEYS)

                local chunk_dir = LrPathUtils.child(
                    temp_root,
                    string.format('lrcgallery-smartsync-%s-%d', run_id, chunk_idx)
                )
                LrFileUtils.createAllDirectories(chunk_dir)

                progress:setCaption(string.format(
                    'Chunk %d / %d — Rendering %d photos (uploaded %d / %d, failed %d)...',
                    chunk_idx,
                    total_chunks,
                    #chunk_photos,
                    uploaded,
                    total_u,
                    upload_failed
                ))

                local exportSession = LrExportSession {
                    photosToExport = chunk_photos,
                    exportSettings = build_export_settings(serviceSettings, chunk_dir),
                }

                if not exportSession then
                    LrFileUtils.delete(chunk_dir)
                    upload_failed = upload_failed + #chunk_photos
                    progress:setPortionComplete(uploaded + upload_failed, total_u)
                else
                    exportSession:doExportOnCurrentTask()

                    local records = {}
                    for _, rendition in exportSession:renditions { stopIfCanceled = true } do
                        if is_stopped() then
                            canceled = true
                            break
                        end

                        local success, pathOrMessage = rendition:waitForRender()
                        local path = success and (pathOrMessage or rendition.destinationPath) or nil
                        if success and path and LrFileUtils.exists(path) then
                            local r_photo = rendition.photo
                            local meta_ok, meta_or_err = LrTasks.pcall(function()
                                return MetadataHelper.buildIngestMetadataFromTables(
                                    r_photo,
                                    serviceSettings,
                                    raw_map[r_photo],
                                    fmt_map[r_photo]
                                )
                            end)
                            if meta_ok and meta_or_err then
                                records[#records + 1] = {
                                    path = path,
                                    meta = meta_or_err,
                                }
                            else
                                log_error('SmartSync metadata build error: ' .. tostring(meta_or_err))
                                if LrFileUtils.exists(path) then
                                    LrFileUtils.delete(path)
                                end
                                upload_failed = upload_failed + 1
                                progress:setPortionComplete(uploaded + upload_failed, total_u)
                            end
                        else
                            upload_failed = upload_failed + 1
                            progress:setPortionComplete(uploaded + upload_failed, total_u)
                        end
                    end

                    if canceled or #records == 0 then
                        for _, rec in ipairs(records) do
                            if LrFileUtils.exists(rec.path) then
                                LrFileUtils.delete(rec.path)
                            end
                        end
                        if LrFileUtils.exists(chunk_dir) then
                            LrFileUtils.delete(chunk_dir)
                        end
                    else
                        while active_chunk_uploads > 0 do
                            if is_stopped() then
                                canceled = true
                                break
                            end
                            LrTasks.sleep(0.05)
                        end

                        if canceled then
                            for _, rec in ipairs(records) do
                                if LrFileUtils.exists(rec.path) then
                                    LrFileUtils.delete(rec.path)
                                end
                            end
                            if LrFileUtils.exists(chunk_dir) then
                                LrFileUtils.delete(chunk_dir)
                            end
                        else
                            active_chunk_uploads = active_chunk_uploads + 1
                            local upload_records = records
                            local upload_dir = chunk_dir
                            local upload_chunk_idx = chunk_idx

                            LrTasks.startAsyncTask(function()
                                local in_flight = 0
                                for _, rec in ipairs(upload_records) do
                                    while in_flight >= concurrency do
                                        LrTasks.sleep(0.05)
                                    end
                                    if is_stopped() then
                                        canceled = true
                                        if LrFileUtils.exists(rec.path) then
                                            LrFileUtils.delete(rec.path)
                                        end
                                    else
                                        in_flight = in_flight + 1
                                        local item = rec
                                        LrTasks.startAsyncTask(function()
                                            local task_ok, upload_ok = LrTasks.pcall(function()
                                                local ok_u, _ = ApiClient.uploadPhoto(
                                                    serverUrl,
                                                    syncToken,
                                                    item.meta.lrc_uuid,
                                                    item.meta,
                                                    item.path
                                                )
                                                if LrFileUtils.exists(item.path) then
                                                    LrFileUtils.delete(item.path)
                                                end
                                                return ok_u
                                            end)
                                            if not task_ok then
                                                log_error('SmartSync upload error: ' .. tostring(upload_ok))
                                                if LrFileUtils.exists(item.path) then
                                                    LrFileUtils.delete(item.path)
                                                end
                                                upload_failed = upload_failed + 1
                                            elseif upload_ok then
                                                uploaded = uploaded + 1
                                            else
                                                upload_failed = upload_failed + 1
                                            end
                                            in_flight = in_flight - 1
                                            progress:setPortionComplete(uploaded + upload_failed, total_u)
                                            progress:setCaption(string.format(
                                                'Chunk %d / %d — Uploaded %d / %d (failed %d)',
                                                upload_chunk_idx,
                                                total_chunks,
                                                uploaded,
                                                total_u,
                                                upload_failed
                                            ))
                                        end)
                                    end
                                end

                                while in_flight > 0 do
                                    LrTasks.sleep(0.05)
                                end
                                if LrFileUtils.exists(upload_dir) then
                                    LrFileUtils.delete(upload_dir)
                                end
                                active_chunk_uploads = active_chunk_uploads - 1
                            end)
                        end
                    end
                end

                if canceled then
                    break
                end
            end

            while active_chunk_uploads > 0 do
                LrTasks.sleep(0.1)
            end
        end

        -- Phase 4: Optional safe deletion prune (scans full catalog UUIDs; skipped for Selected scope)
        local pruned_count = 0
        if opts.pruneDeleted and can_prune and next(kept_uuid_set) ~= nil and not canceled and not is_stopped() then
            progress:setCaption('Checking server for photos removed from Lightroom...')
            local ok_u, res_u = ApiClient.listUuids(serverUrl, syncToken)
            if not ok_u or type(res_u) ~= 'table' then
                progress:done()
                LrDialogs.message('LRCGallery UUID List Failed', tostring(res_u or 'network error'), 'warning')
                return
            end

            local orphan_uuids = {}
            for _, remote_uuid in ipairs(res_u.lrc_uuids or {}) do
                if not kept_uuid_set[remote_uuid] then
                    orphan_uuids[#orphan_uuids + 1] = remote_uuid
                end
            end

            if #orphan_uuids > 0 then
                local confirm = LrDialogs.confirm(
                    'Prune Deleted Photos from Server?',
                    string.format(
                        'Found %d photo(s) on the server that were deleted or rejected in Lightroom.\nRemove them from the web gallery? (Your Lightroom catalog is never modified.)',
                        #orphan_uuids
                    ),
                    'Remove from Server',
                    'Keep on Server'
                )
                if confirm == 'ok' then
                    for start_idx = 1, #orphan_uuids, 200 do
                        local end_idx = math.min(#orphan_uuids, start_idx + 199)
                        local chunk = {}
                        for i = start_idx, end_idx do
                            chunk[#chunk + 1] = orphan_uuids[i]
                        end
                        local ok_d, res_d = ApiClient.deletePhotos(serverUrl, syncToken, chunk)
                        if ok_d and type(res_d) == 'table' then
                            pruned_count = pruned_count + (tonumber(res_d.deleted) or #chunk)
                        end
                    end
                end
            end
        end

        progress:done()

        local heading = canceled and 'LRCGallery Sync Canceled' or 'LRCGallery Sync Complete'
        local pull_line = string.format('Pulled from web (ratings/flags/favorites): %d', pulled_count)
        if pull_status_note then
            pull_line = pull_line .. '\n' .. pull_status_note
        end
        LrDialogs.message(
            heading,
            string.format(
                '%s\nScope scanned: %d photo(s)\nUploaded (new / Develop-edited): %d\nMetadata updated (zero render): %d\nAlready up-to-date: %d\nPruned from server: %d\nFailed: %d',
                pull_line,
                #candidates,
                uploaded,
                meta_updated,
                up_to_date_count,
                pruned_count,
                upload_failed + meta_failed
            ),
            (upload_failed + meta_failed) > 0 and 'warning' or 'info'
        )
    end)

    if not run_ok then
        log_error(run_err)
        LrDialogs.message('LRCGallery Smart Sync Error', tostring(run_err), 'critical')
    end
end)
