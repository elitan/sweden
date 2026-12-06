-- add_enrichment_explainer: plain-Swedish explainer (problem today, what the proposal does,
-- expected effect, a concrete example, who is affected), produced from prompt v2 onwards.
ALTER TABLE document_enrichments ADD COLUMN explainer_json JSON;
