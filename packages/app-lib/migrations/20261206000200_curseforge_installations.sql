CREATE TABLE curseforge_installations (
    instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
    project_id INTEGER NOT NULL,
    sha1 TEXT NOT NULL,
    PRIMARY KEY (instance_id, project_id)
);
