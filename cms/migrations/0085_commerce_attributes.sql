CREATE TABLE commerce_attributes (
 id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, labels TEXT NOT NULL CHECK(json_valid(labels)),
 unit TEXT, position INTEGER NOT NULL DEFAULT 0, filterable INTEGER NOT NULL CHECK(filterable IN (0,1)),
 kind TEXT NOT NULL CHECK(kind IN ('product','variant')), version INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE commerce_attribute_values (
 id INTEGER PRIMARY KEY, attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 code TEXT NOT NULL, labels TEXT NOT NULL CHECK(json_valid(labels)), position INTEGER NOT NULL DEFAULT 0,
 color TEXT, image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
 UNIQUE(attr_id,code), UNIQUE(attr_id,id)
);
CREATE TABLE commerce_product_attributes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(entry_id,attr_id,value_id)
);
CREATE TABLE commerce_attribute_axes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 axis INTEGER NOT NULL CHECK(axis BETWEEN 1 AND 3), attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 PRIMARY KEY(entry_id,axis), UNIQUE(entry_id,attr_id)
);
CREATE TABLE commerce_variant_attributes (
 variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(variant_id,attr_id)
);
CREATE INDEX idx_cpa_value ON commerce_product_attributes(attr_id,value_id,entry_id);
CREATE INDEX idx_cva_value ON commerce_variant_attributes(attr_id,value_id,variant_id);

-- Existing stores retain their enabled/disabled state and custom rewrite rules.
WITH additions(key,label) AS (VALUES ('product_brand','Brands'),('product_collection','Collections'))
INSERT INTO taxonomy_definitions
(key,label,hierarchical,public,settings_json,rewrite_base,owner_kind,owner_id,provider_status,declaration_state)
SELECT a.key,a.label,0,1,t.settings_json,NULL,'core',NULL,t.provider_status,t.declaration_state
FROM additions a CROSS JOIN taxonomy_definitions t
WHERE t.key='product_tag' AND t.owner_kind='core'
AND NOT EXISTS (SELECT 1 FROM taxonomy_definitions x WHERE x.key=a.key)
ORDER BY a.key LIMIT MAX(0,64-(SELECT count(*) FROM taxonomy_definitions));

INSERT INTO content_type_taxonomy_eligibility
(content_type_key,taxonomy_kind,owner_kind,owner_id,provider_status,declaration_state)
SELECT 'product',t.key,'core',NULL,t.provider_status,t.declaration_state
FROM taxonomy_definitions t
WHERE t.key IN ('product_brand','product_collection') AND t.owner_kind='core'
AND EXISTS (SELECT 1 FROM content_type_taxonomy_eligibility WHERE content_type_key='product' AND taxonomy_kind='product_tag' AND owner_kind='core')
AND NOT EXISTS (SELECT 1 FROM content_type_taxonomy_eligibility x WHERE x.content_type_key='product' AND x.taxonomy_kind=t.key);
