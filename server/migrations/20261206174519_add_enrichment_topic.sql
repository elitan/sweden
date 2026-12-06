-- add_enrichment_topic: from prompt v3 each summary also says which everyday topic the document is
-- about (so visitors can browse by "skola", "vård" …) and when the proposed rules take effect.
ALTER TABLE document_enrichments ADD COLUMN topic TEXT CHECK (topic IN ('vard', 'skola', 'brott', 'ekonomi', 'arbete', 'migration', 'miljo', 'forsvar', 'boende', 'familj', 'demokrati', 'omvarld'));
ALTER TABLE document_enrichments ADD COLUMN in_force_date DATE;
CREATE INDEX enrichments_in_force_idx ON document_enrichments (in_force_date);
