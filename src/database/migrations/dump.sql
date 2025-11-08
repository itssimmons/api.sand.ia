create keyspace if not exists sand_ia with replication = { 'class': 'SimpleStrategy', 'replication_factor': '1' } and durable_writes = true;

-- Example for multiple data centers (production):	
-- 'class': 'NetworkTopologyStrategy', 'DC1': 3

use sand_ia;

create table if not exists projects (
	owner_id timeuuid,
	project_id timeuuid,
	name text,
	logo_url text,
	primary key(owner_id, project_id)
);

create type project_tree_metadata (
		is_dir boolean,
		mimetype text,
		bytes bigint,
		last_update timestamp,
		created_at timestamp
);

create table if not exists project_trees (
		project_id uuid,
		owner_id timeuuid,
		path text,
		bucket text,
		metadata frozen<project_tree_metadata>,
		primary key((owner_id, project_id), path)
);

create table if not exists users (
		id timeuuid,
		sid text,
		mac varchar,
		primary key((id, sid), mac)
);
