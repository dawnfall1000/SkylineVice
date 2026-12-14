# Scripts

- `kanban_next.py` - event feed for the director (one batch per run; restart after each wake).
- Router: the live copy is `~/AppData/Local/hermes/scripts/kanban_router.py` (Windows Hermes home).
  It needs `plugin-data/advanced-delegation/routes.json` (run `route_ledger.py sync-routes` first);
  route provider/model come from each route's `where` and `model` fields. State file:
  `plugin-data/advanced-delegation/kanban-router-state.json` (seed it with manual pins so their
  outcomes are logged under the right route; several routes can share one model, so the
  model->route reverse map is ambiguous without it).
