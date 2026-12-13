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

local bind = LrView.bind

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

local function batch_scan_metadata(catalog, photos, keys, progress, on_progress)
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

        local ok, map = LrTasks.pcall(function()
            return catalog:batchGetRawMetadata(slice, keys)
        end)

        if ok and type(map) == 'table' then
            for _, p in ipairs(slice) do
                result[p] = map[p] or {}
            end
        else
            for _, p in ipairs(slice) do
                local ok_p, tbl = LrTasks.pcall(function()
                    return {
                        uuid = p:getRawMetadata('uuid'),
                        fileFormat = p:getRawMetadata('fileFormat'),
                        pickStatus = p:getRawMetadata('pickStatus'),
                        dateTimeOriginal = p:getRawMetadata('dateTimeOriginal'),
                    }
                end)
                result[p] = (ok_p and type(tbl) == 'table') and tbl or {}
            end
        end

        if on_progress then
            on_progress(end_idx, total)
        end
        LrTasks.yield()
    end

    return result, false
end

local function show_config_dialog(context, defaults, hasSelection)
    local f = LrView.osFactory()
    local props = LrBinding.makePropertyTable(context)
    props.source = hasSelection and 'selected' or 'catalog_no_rejects'
    props.chunkSize = 100
    props.concurrency = defaults.concurrency or 6
    props.skipExisting = true
    props.newestFirst = defaults.newestFirst ~= false

    local source_items = {
        { title = 'Entire Catalog (excluding Videos & Rejects)', value = 'catalog_no_rejects' },
        { title = 'Entire Catalog (all non-Video photos)', value = 'catalog_all' },
    }
    if hasSelection then
        table.insert(source_items, 1, { title = 'Currently Selected Photos', value = 'selected' })
    end

    local contents = f:column {
        bind_to_object = props,
        spacing = f:control_spacing(),
        f:static_text {
            title = 'Exports in clean chunks so Lightroom stays fast across 60k-200k photos.\nChecks your NAS first so already-uploaded photos are never re-rendered.',
            width_in_chars = 56,
            height_in_lines = 2,
        },
        f:row {
            f:static_text { title = 'Source:', width = LrView.share 'bf_lbl' },
            f:popup_menu {
                value = bind 'source',
                items = source_items,
            },
        },
        f:row {
            f:static_text { title = 'Chunk Size:', width = LrView.share 'bf_lbl' },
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
            f:static_text { title = 'Upload Workers:', width = LrView.share 'bf_lbl' },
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
        f:row {
            f:static_text { title = '', width = LrView.share 'bf_lbl' },
            f:checkbox {
                title = 'Skip already-uploaded photos on NAS (zero re-render)',
                value = bind 'skipExisting',
            },
        },
        f:row {
            f:static_text { title = '', width = LrView.share 'bf_lbl' },
            f:checkbox {
                title = 'Prioritize newest capture dates first',
                value = bind 'newestFirst',
            },
        },
    }

    local res = LrDialogs.presentModalDialog {
        title = 'LRCGallery: Fast Backfill (Auto-Chunked)',
        contents = contents,
        actionVerb = 'Start Backfill',
    }
    if res ~= 'ok' then
        return nil
    end

    return {
        source = props.source,
        chunkSize = tonumber(props.chunkSize) or 100,
        concurrency = tonumber(props.concurrency) or 6,
        skipExisting = props.skipExisting == true,
        newestFirst = props.newestFirst == true,
    }
end

local function log_error(msg)
    local path = LrPathUtils.child(LrPathUtils.getStandardFilePath('temp'), 'lrcgallery-backfill.log')
    local f = io.open(path, 'a')
    if f then
        f:write(os.date('%Y-%m-%d %H:%M:%S ') .. tostring(msg) .. '\n')
        f:close()
    end
end

LrFunctionContext.postAsyncTaskWithContext('LRCGalleryFastBackfill', function(context)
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
            concurrency = math.max(6, math.min(8, math.floor(tonumber(serviceSettings.uploadConcurrency) or 6))),
            newestFirst = serviceSettings.newestFirst ~= false,
        }, #selected > 1)
        if not opts then
            return
        end

        local sessionGuard = _G.LRCGALLERY_SESSION_ID
        local progress = LrProgressScope {
            title = 'LRCGallery: Fast Backfill',
        }
        progress:setCancelable(true)

        -- Gather candidates
        local raw_candidates
        if opts.source == 'selected' then
            raw_candidates = selected
        else
            progress:setCaption('Reading catalog photo list...')
            raw_candidates = catalog:getAllPhotos() or {}
        end

        if #raw_candidates == 0 then
            progress:done()
            LrDialogs.message('LRCGallery Fast Backfill', 'No photos found for the chosen source.', 'info')
            return
        end

        progress:setCaption(string.format('Scanning %d catalog entries...', #raw_candidates))
        local meta_map, scan_canceled = batch_scan_metadata(
            catalog,
            raw_candidates,
            { 'uuid', 'fileFormat', 'pickStatus', 'dateTimeOriginal' },
            progress,
            function(done_n, total_n)
                progress:setCaption(string.format('Scanning catalog: %d / %d', done_n, total_n))
            end
        )
        if scan_canceled or not meta_map then
            progress:done()
            return
        end

        local exclude_rejects = (opts.source == 'catalog_no_rejects')
        local candidates = {}
        local video_skipped = 0
        local reject_skipped = 0

        for _, p in ipairs(raw_candidates) do
            local m = meta_map[p] or {}
            local fmt = m.fileFormat
            local pf = tonumber(m.pickStatus) or 0
            local uuid = m.uuid
            if fmt == 'VIDEO' then
                video_skipped = video_skipped + 1
            elseif exclude_rejects and pf == -1 then
                reject_skipped = reject_skipped + 1
            elseif uuid and uuid ~= '' then
                local dt = type(m.dateTimeOriginal) == 'number' and m.dateTimeOriginal or 0
                candidates[#candidates + 1] = {
                    photo = p,
                    uuid = uuid,
                    captured = dt,
                }
            end
        end

        if opts.newestFirst then
            table.sort(candidates, function(a, b)
                return a.captured > b.captured
            end)
        end

        -- Phase 1: Manifest pre-check (zero pixel rendering for existing NAS photos)
        local todo_photos = {}
        local already_on_nas = 0

        if opts.skipExisting then
            local check_batch_size = 1000
            local total_c = #candidates
            for start_idx = 1, total_c, check_batch_size do
                if progress:isCanceled() or _G.LRCGALLERY_PAUSED == true or _G.LRCGALLERY_SESSION_ID ~= sessionGuard then
                    progress:done()
                    return
                end
                local end_idx = math.min(total_c, start_idx + check_batch_size - 1)
                local batch = {}
                local slice_by_uuid = {}
                for i = start_idx, end_idx do
                    local c = candidates[i]
                    batch[#batch + 1] = { lrc_uuid = c.uuid }
                    slice_by_uuid[c.uuid] = c.photo
                end

                local ok_chk, chk_res = ApiClient.checkManifest(serverUrl, syncToken, batch)
                if not ok_chk or type(chk_res) ~= 'table' then
                    progress:done()
                    LrDialogs.message('LRCGallery Manifest Check Failed', tostring(chk_res or 'network error'), 'critical')
                    return
                end

                local need_set = {}
                for _, u in ipairs(chk_res.need_upload or {}) do
                    need_set[u] = true
                end
                for i = start_idx, end_idx do
                    local c = candidates[i]
                    if need_set[c.uuid] then
                        todo_photos[#todo_photos + 1] = c.photo
                    else
                        already_on_nas = already_on_nas + 1
                    end
                end

                progress:setPortionComplete(end_idx, math.max(total_c, 1))
                progress:setCaption(string.format(
                    'Checking NAS: %d / %d (%d already uploaded, %d queued)',
                    end_idx,
                    total_c,
                    already_on_nas,
                    #todo_photos
                ))
            end
        else
            for _, c in ipairs(candidates) do
                todo_photos[#todo_photos + 1] = c.photo
            end
        end

        if #todo_photos == 0 then
            progress:done()
            LrDialogs.message(
                'LRCGallery Fast Backfill',
                string.format(
                    'Nothing to render or upload.\n\nAlready on NAS: %d\nVideos skipped: %d\nRejects skipped: %d',
                    already_on_nas,
                    video_skipped,
                    reject_skipped
                ),
                'info'
            )
            return
        end

        -- Phase 2: Double-buffered LrExportSession render + concurrent upload
        local total_todo = #todo_photos
        local chunk_size = math.max(50, opts.chunkSize)
        local total_chunks = math.ceil(total_todo / chunk_size)
        local concurrency = math.max(1, math.min(8, opts.concurrency))
        local run_id = tostring(math.floor(LrDate.currentTime()))
        local temp_root = LrPathUtils.getStandardFilePath('temp')

        local uploaded = 0
        local failed = 0
        local canceled = false
        local active_chunk_uploads = 0

        local function is_stopped()
            return progress:isCanceled() or _G.LRCGALLERY_PAUSED == true or _G.LRCGALLERY_SESSION_ID ~= sessionGuard
        end

        progress:setPortionComplete(0, total_todo)

        for chunk_idx = 1, total_chunks do
            if is_stopped() then
                canceled = true
                break
            end

            local start_i = (chunk_idx - 1) * chunk_size + 1
            local end_i = math.min(total_todo, chunk_idx * chunk_size)
            local chunk_photos = {}
            for i = start_i, end_i do
                chunk_photos[#chunk_photos + 1] = todo_photos[i]
            end

            local raw_map = batch_get_raw_map(catalog, chunk_photos, RAW_META_KEYS)
            local fmt_map = batch_get_fmt_map(catalog, chunk_photos, FMT_META_KEYS)

            local chunk_dir = LrPathUtils.child(
                temp_root,
                string.format('lrcgallery-backfill-%s-%d', run_id, chunk_idx)
            )
            LrFileUtils.createAllDirectories(chunk_dir)

            progress:setCaption(string.format(
                'Chunk %d / %d — Rendering %d photos (uploaded %d / %d, failed %d)...',
                chunk_idx,
                total_chunks,
                #chunk_photos,
                uploaded,
                total_todo,
                failed
            ))

            local exportSession = LrExportSession {
                photosToExport = chunk_photos,
                exportSettings = build_export_settings(serviceSettings, chunk_dir),
            }

            if not exportSession then
                LrFileUtils.delete(chunk_dir)
                failed = failed + #chunk_photos
                progress:setPortionComplete(uploaded + failed, total_todo)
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
                            log_error('FastBackfill metadata build error: ' .. tostring(meta_or_err))
                            if LrFileUtils.exists(path) then
                                LrFileUtils.delete(path)
                            end
                            failed = failed + 1
                            progress:setPortionComplete(uploaded + failed, total_todo)
                        end
                    else
                        failed = failed + 1
                        progress:setPortionComplete(uploaded + failed, total_todo)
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
                    -- Keep at most 1 chunk uploading in background while next chunk renders.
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
                                            local ok_u, err_u = ApiClient.uploadPhoto(
                                                serverUrl,
                                                syncToken,
                                                item.meta.lrc_uuid,
                                                item.meta,
                                                item.path
                                            )
                                            if LrFileUtils.exists(item.path) then
                                                LrFileUtils.delete(item.path)
                                            end
                                            return ok_u, err_u
                                        end)
                                        if not task_ok then
                                            log_error('FastBackfill upload error: ' .. tostring(upload_ok))
                                            if LrFileUtils.exists(item.path) then
                                                LrFileUtils.delete(item.path)
                                            end
                                            failed = failed + 1
                                        elseif upload_ok then
                                            uploaded = uploaded + 1
                                        else
                                            failed = failed + 1
                                        end
                                        in_flight = in_flight - 1
                                        progress:setPortionComplete(uploaded + failed, total_todo)
                                        progress:setCaption(string.format(
                                            'Chunk %d / %d — Uploaded %d / %d (skipped %d, failed %d)',
                                            upload_chunk_idx,
                                            total_chunks,
                                            uploaded,
                                            total_todo,
                                            already_on_nas,
                                            failed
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

        progress:done()

        local heading = canceled and 'LRCGallery Fast Backfill Paused/Canceled' or 'LRCGallery Fast Backfill Complete'
        LrDialogs.message(
            heading,
            string.format(
                'Uploaded: %d\nAlready on NAS (skipped, zero re-render): %d\nFailed: %d\nVideos skipped: %d\nRejects skipped: %d',
                uploaded,
                already_on_nas,
                failed,
                video_skipped,
                reject_skipped
            ),
            failed > 0 and 'warning' or 'info'
        )
    end)
    if not run_ok then
        log_error(run_err)
        LrDialogs.message('LRCGallery Fast Backfill Error', tostring(run_err), 'critical')
    end
end)
