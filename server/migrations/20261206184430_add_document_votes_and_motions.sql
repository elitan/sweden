-- Store Riksdag party-by-party voting breakdowns and follow-up opposition motions on committee reports (`bet`).
ALTER TABLE documents ADD COLUMN party_votes_json JSON;
ALTER TABLE documents ADD COLUMN motions_json JSON;
