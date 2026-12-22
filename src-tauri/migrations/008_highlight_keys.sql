-- REF-043: destaque das teclas pressionadas na prévia, desligado por padrão.
-- Guarda só a escolha; nenhuma tecla é registrada. Aditiva.
ALTER TABLE device_preferences ADD COLUMN highlight_keys INTEGER NOT NULL DEFAULT 0
    CHECK (highlight_keys IN (0, 1));
ALTER TABLE model_preferences ADD COLUMN highlight_keys INTEGER NOT NULL DEFAULT 0
    CHECK (highlight_keys IN (0, 1));
