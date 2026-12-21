-- Revision: 0001
CREATE TABLE categories
(
    id   INTEGER PRIMARY KEY,
    name VARCHAR NOT NULL
        CONSTRAINT uq_categories_name UNIQUE
)
