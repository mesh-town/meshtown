/* A one-slot `/api/overview` reply around a main-network snapshot; `null`/`undefined` stay as they are (an empty reply). */
export const overviewOf = (state) => (state == null ? state : { api: 2, nets: [], slots: [{ slot: "main", state, members: null }], restart_slots: [] });
