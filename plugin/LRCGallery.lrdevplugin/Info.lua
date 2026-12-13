return {
    LrSdkVersion = 11.0,
    LrSdkMinimumVersion = 11.0,
    LrToolkitIdentifier = 'com.lrcgallery.publish',
    LrPluginName = 'LRCGallery',

    LrInitPlugin = 'Init.lua',
    LrShutdownPlugin = 'Shutdown.lua',

    LrExportServiceProvider = {
        title = 'LRCGallery',
        file = 'ServiceProvider.lua',
    },

    LrLibraryMenuItems = {
        {
            title = 'LRCGallery: Sync Now (Push & Pull)...',
            file = 'SmartSync.lua',
        },
        {
            title = 'LRCGallery: Fast Backfill (Auto-Chunked)...',
            file = 'FastBackfill.lua',
        },
        {
            title = 'LRCGallery: Sync Metadata Changes Now',
            file = 'MetadataSync.lua',
        },
        {
            title = 'LRCGallery: Preview Pending Back-Sync (Dry Run)',
            file = 'PreviewOutboxMenu.lua',
        },
        {
            title = 'LRCGallery: Pull Pending Ratings from Server',
            file = 'PullOutboxMenu.lua',
        },
        {
            title = 'LRCGallery: Pause / Resume Sync',
            file = 'TogglePause.lua',
        },
    },

    VERSION = { major = 0, minor = 1, revision = 1, build = 1 },
}
