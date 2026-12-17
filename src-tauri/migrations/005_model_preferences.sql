-- REF-020: preferências de apresentação por modelo, para unidades que não
-- informam identificador único. Não cria identidade física: a chave é o modelo
-- do catálogo. Aditiva: device_preferences e os demais dados ficam intactos.
CREATE TABLE model_preferences (
    model TEXT PRIMARY KEY,
    custom_display_name TEXT,
    battery_json TEXT NOT NULL DEFAULT '{"mode":"global"}',
    keyboard_json TEXT NOT NULL DEFAULT '{"mode":"global"}'
) STRICT;
