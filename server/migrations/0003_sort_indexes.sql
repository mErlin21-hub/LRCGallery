-- Additional composite indexes for selectable photo sort orders
CREATE INDEX IF NOT EXISTS idx_photos_updated     ON photos(is_deleted, updated_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_rating_desc ON photos(is_deleted, rating DESC, captured_at DESC, id DESC);
