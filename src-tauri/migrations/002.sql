ALTER TABLE projects ADD COLUMN repo_path TEXT;
CREATE UNIQUE INDEX projects_repo_path ON projects(repo_path);
PRAGMA user_version=2;
