CREATE TABLE IF NOT EXISTS url_entry (
    url VARCHAR(255) PRIMARY KEY NOT NULL,
    count BIGINT
);

CREATE TABLE IF NOT EXISTS riddle_entry (
    id BIGINT PRIMARY KEY NOT NULL,
    created_at TIMESTAMP,
    prime_limit BIGINT NOT NULL,
    product BIGINT NOT NULL,
    product_limit BIGINT NOT NULL,
    step_count BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS riddle_created_at ON riddle_entry(created_at);
