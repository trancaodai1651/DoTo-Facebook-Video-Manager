CREATE TABLE api_request_metrics(
 id INTEGER PRIMARY KEY, created INTEGER NOT NULL, session TEXT NOT NULL, app_ref TEXT NOT NULL,
 page TEXT NOT NULL,account TEXT NOT NULL,token_kind TEXT NOT NULL,version TEXT NOT NULL,
 endpoint TEXT NOT NULL,category TEXT NOT NULL,method TEXT NOT NULL,job INTEGER,queue INTEGER,
 elapsed_ms INTEGER,status INTEGER,code INTEGER,subcode INTEGER,retry INTEGER,success INTEGER,
 throttle INTEGER,subrequests INTEGER,peak INTEGER, calls INTEGER,cpu INTEGER,wall INTEGER,retry_after INTEGER,error TEXT);
CREATE INDEX api_time ON api_request_metrics(created);
CREATE INDEX api_page ON api_request_metrics(page,created);
CREATE TABLE api_usage_snapshots(id INTEGER PRIMARY KEY, request INTEGER REFERENCES api_request_metrics ON DELETE CASCADE,
 created INTEGER,scope TEXT,source TEXT,object_id TEXT,buc TEXT,calls INTEGER,cpu INTEGER,wall INTEGER,peak INTEGER,minutes INTEGER,relevant INTEGER);
CREATE INDEX api_scopes ON api_usage_snapshots(scope,id DESC);
CREATE INDEX api_requests ON api_usage_snapshots(request);
CREATE TABLE api_scope_links(page TEXT,scope TEXT,PRIMARY KEY(page,scope));
CREATE TABLE api_rate_limit_events(id INTEGER PRIMARY KEY,created INTEGER,page TEXT,scope TEXT,event TEXT,request INTEGER,until INTEGER,peak INTEGER);
CREATE INDEX api_events_time ON api_rate_limit_events(created);
CREATE TABLE api_cooldowns(scope TEXT PRIMARY KEY,until INTEGER NOT NULL,updated INTEGER NOT NULL,attempt INTEGER,reason TEXT,source TEXT,review INTEGER DEFAULT 0);
CREATE TABLE api_quota_policies(id INTEGER PRIMARY KEY,created INTEGER,value TEXT);
CREATE TABLE api_recovery_attempts(id INTEGER PRIMARY KEY,scope TEXT,created INTEGER,request INTEGER,result TEXT);
CREATE TABLE api_daily(day INTEGER PRIMARY KEY,http INTEGER,subrequests INTEGER,success INTEGER,throttles INTEGER,deleted INTEGER,peak INTEGER);
CREATE TABLE api_schedule(page TEXT PRIMARY KEY,level INTEGER,stable INTEGER,updated INTEGER,last_probe INTEGER DEFAULT 0,last_delete INTEGER DEFAULT 0);
ALTER TABLE deletion_queues ADD COLUMN group_done INTEGER NOT NULL DEFAULT 0;
ALTER TABLE deletion_queues ADD COLUMN group_no INTEGER NOT NULL DEFAULT 1;
ALTER TABLE deletion_queues ADD COLUMN group_cap INTEGER NOT NULL DEFAULT 0;
ALTER TABLE deletion_queues ADD COLUMN last_action INTEGER NOT NULL DEFAULT 0;
INSERT INTO api_cooldowns(scope,until,updated,attempt,reason,source)
 SELECT 'app:*',max(created+wait),max(created),0,'COOLDOWN','legacy' FROM api_usage HAVING max(created+wait)>unixepoch();
UPDATE settings SET value=json_set(value,'$.thresholds',json('[50,70,80,85]')) WHERE json_extract(value,'$.thresholds')='[50,70,85,95]';
PRAGMA user_version=2;
