-- add_budget_audience_review: from prompt v4 each summary also extracts structured budget impact
-- (annual SEK net effect from the state's perspective + short summary), canonical affected groups
-- for filtering ("Vem påverkas"), and named review remarks from remissinstanser & Lagrådet.
ALTER TABLE document_enrichments ADD COLUMN budget_impact_sek INTEGER;
ALTER TABLE document_enrichments ADD COLUMN budget_impact_summary TEXT;
ALTER TABLE document_enrichments ADD COLUMN affected_groups_json JSON;
ALTER TABLE document_enrichments ADD COLUMN review_remarks_json JSON;
