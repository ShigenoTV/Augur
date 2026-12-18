import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import uniques_data


def test_uniques_par_base() -> None:
    lignes = [
        '{"name": "Ab Aeterno", "refName": "Ab Aeterno", "namespace": "UNIQUE", "unique": {"base": "Grand Cuisses"}}',
        '{"name": "Autre", "namespace": "UNIQUE", "unique": {"base": "Grand Cuisses"}}',
        '{"name": "Ab Aeterno", "namespace": "UNIQUE", "unique": {"base": "Grand Cuisses"}}',
        '{"name": "Grand Cuisses", "namespace": "ITEM"}',
        "",
    ]
    assert uniques_data.construire(lignes) == {"Grand Cuisses": ["Ab Aeterno", "Autre"]}
