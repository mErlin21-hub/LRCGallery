local LrApplication = import 'LrApplication'
local LrDialogs = import 'LrDialogs'
local LrProgressScope = import 'LrProgressScope'
local LrTasks = import 'LrTasks'

local ApiClient = require 'ApiClient'
local MetadataHelper = require 'MetadataHelper'

local function collect_published_photos_from_service(service)
    local by_uuid = {}
    local list = {}

    local function walk_collections(cols)
        for _, col in ipairs(cols) do
            local pub_photos = col:getPublishedPhotos() or {}
            for _, pub in ipairs(pub_photos) do
                local photo = pub:getPhoto()
                if photo then
                    local uuid = photo:getRawMetadata('uuid')
                    if uuid and not by_uuid[uuid] then
                        by_uuid[uuid] = photo
                        list[#list + 1] = photo
                    end
                end
            end
        end
    end

    walk_collections(service:getChildCollections() or {})
    local function walk_sets(sets)
        for _, s in ipairs(sets) do
            walk_collections(s:getChildCollections() or {})
            walk_sets(s:getChildCollectionSets() or {})
        end
    end
    walk_sets(service:getChildCollectionSets() or {})

    return by_uuid, list
end

LrTasks.startAsyncTask(function()
    if _G.LRCGALLERY_PAUSED == true then
        LrDialogs.showBezel('LRCGallery Sync is Paused', 2.5)
        return
    end

    local catalog = LrApplication.activeCatalog()
    local services = catalog:getPublishServices(_PLUGIN.id) or {}
    if #services == 0 then
        LrDialogs.message('LRCGallery', 'No LRCGallery Publish Service configured yet.', 'info')
        return
    end

    local total_updated = 0
    local total_need_upload = 0

    for _, service in ipairs(services) do
        local settings = service:getPublishSettings() or {}
        local serverUrl = settings.serverUrl
        local syncToken = settings.syncToken
        local by_uuid, photos = collect_published_photos_from_service(service)

        local progress = LrProgressScope {
            title = string.format('LRCGallery Metadata Sync (%s)', service:getName()),
        }

        local meta_by_uuid = {}
        local check_batch = {}
        local need_metadata_uuids = {}

        for i, photo in ipairs(photos) do
            if progress:isCanceled() then
                break
            end
            progress:setPortionComplete(i, math.max(#photos, 1))

            local meta = MetadataHelper.buildIngestMetadata(photo, settings)
            meta_by_uuid[meta.lrc_uuid] = meta
            check_batch[#check_batch + 1] = {
                lrc_uuid = meta.lrc_uuid,
                develop_hash = meta.develop_hash,
                meta_hash = meta.meta_hash,
            }

            if #check_batch >= 500 or i == #photos then
                local ok, res = ApiClient.checkManifest(serverUrl, syncToken, check_batch)
                if ok and type(res) == 'table' then
                    for _, u in ipairs(res.need_metadata or {}) do
                        need_metadata_uuids[#need_metadata_uuids + 1] = u
                    end
                    total_need_upload = total_need_upload + #(res.need_upload or {})
                end
                check_batch = {}
            end
        end

        local push_batch = {}
        for i, uuid in ipairs(need_metadata_uuids) do
            if progress:isCanceled() then
                break
            end
            local meta = meta_by_uuid[uuid]
            if meta then
                push_batch[#push_batch + 1] = meta
            end
            if #push_batch >= 500 or i == #need_metadata_uuids then
                local ok, res = ApiClient.batchMetadata(serverUrl, syncToken, push_batch)
                if ok and type(res) == 'table' then
                    total_updated = total_updated + (res.updated or 0)
                end
                push_batch = {}
            end
        end

        progress:done()
    end

    LrDialogs.message(
        'LRCGallery Metadata Sync Complete',
        string.format(
            'Updated metadata for %d photos without re-rendering pixels.\n(%d photos have pending pixel/develop changes—click Publish to upload them.)',
            total_updated,
            total_need_upload
        ),
        'info'
    )
end)
