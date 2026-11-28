-- NULL follows the tracker suggestion; empty explicitly removes the link from the owner dashboard.
ALTER TABLE projects ADD COLUMN private_repo_url TEXT;
