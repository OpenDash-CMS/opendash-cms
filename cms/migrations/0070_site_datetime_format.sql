-- Site-wide Date & Time Format configuration in Settings -> General.
ALTER TABLE site_general_settings ADD COLUMN date_format TEXT NOT NULL DEFAULT 'dmy_slash';
ALTER TABLE site_general_settings ADD COLUMN time_format TEXT NOT NULL DEFAULT 'h24';
