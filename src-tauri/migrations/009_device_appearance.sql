-- REF-065: aparência escolhida para o periférico (desenho Alloy Core). NULL é
-- o padrão inicial do modelo. Só apresentação; nada vai ao aparelho. Aditiva.
ALTER TABLE device_preferences ADD COLUMN appearance_json TEXT;
ALTER TABLE model_preferences ADD COLUMN appearance_json TEXT;
