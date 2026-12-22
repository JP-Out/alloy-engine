-- REF-026: episódio de bateria baixa já avisado, para não repetir o aviso depois
-- de reiniciar. A chave é o dono da preferência ("unit:<id>" ou
-- "model:<modelo>"), sem criar identidade física. Aditiva.
CREATE TABLE battery_episodes (
    owner TEXT PRIMARY KEY,
    episode_json TEXT NOT NULL
) STRICT;
