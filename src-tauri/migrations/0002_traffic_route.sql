-- What the rule sent the traffic to (a group, a server, "direct"). `policy` is
-- the server it left through. Empty for rows stored before this version.
ALTER TABLE traffic_analytics ADD COLUMN route TEXT NOT NULL DEFAULT '';
