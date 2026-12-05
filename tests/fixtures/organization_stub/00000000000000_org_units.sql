-- The one object of the organization module that sapiens' migrations and
-- triggers read: the org-unit tree, by id and kind. A test database built by
-- backbone-testing applies this before sapiens' own migrations, so the
-- org-unit kind guards have a node to resolve without the whole organization
-- module.
CREATE SCHEMA IF NOT EXISTS organization;
CREATE TABLE IF NOT EXISTS organization.org_units (
    id   uuid PRIMARY KEY,
    kind text NOT NULL
);
