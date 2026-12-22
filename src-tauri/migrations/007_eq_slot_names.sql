-- REF-013: nomes dos slots da memória do headset, guardados só no Alloy. O
-- dono segue a regra das preferências: unidade com identidade persistente
-- (`unit:<id>`) ou modelo do catálogo (`model:<chave>`). Aditiva.
CREATE TABLE eq_slot_names (
    owner TEXT NOT NULL,
    slot INTEGER NOT NULL CHECK (slot BETWEEN 1 AND 3),
    name TEXT NOT NULL CHECK (length(name) > 0),
    PRIMARY KEY (owner, slot)
) STRICT;
