-- REF-066: imagem do usuário para o periférico. Guarda o identificador da
-- cópia em `device-images/`, o nome do arquivo e se ela está em uso. Aditiva.
ALTER TABLE device_preferences ADD COLUMN picture_json TEXT;
ALTER TABLE model_preferences ADD COLUMN picture_json TEXT;
