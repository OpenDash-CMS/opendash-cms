ALTER TABLE contact_submissions
  ADD COLUMN triage_status TEXT NOT NULL DEFAULT 'unread'
  CHECK (triage_status IN ('unread', 'read', 'spam'));
