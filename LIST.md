# Run a simple flow

Goal: **Input → Sum → Output** runs when you hit Start, and the result shows up.

Already done: projects, flow list, canvas, place nodes from catalog, Start/Stop chrome, save/load.

## 1. Graph model

- [ ] Give each canvas node a stable `id`
- [ ] Add edges (`from_node`, `from_port`, `to_node`, `to_port`)
- [ ] Persist nodes + edges in project JSON
- [ ] Reject cycles (or detect them and refuse to run)

## 2. Ports and wiring UI

- [ ] Draw input/output ports on nodes
- [ ] Drag from port to port to create an edge
- [ ] Draw edges on the canvas
- [ ] Delete selected edge / node (and clean up edges)

## 3. Node data (v1: numbers)

- [ ] Input node: editable list/array of numbers
- [ ] Process nodes (`Sum`, later `Mean`/`Min`/`Max`): no extra UI yet
- [ ] Output node: shows last run value
- [ ] Persist node params with the flow

## 4. Values and contracts

- [ ] Define a tiny value type for v1 (e.g. `Numbers(Vec<f64>)` + `Text` later)
- [ ] Declare each node kind’s inputs/outputs
- [ ] Validate the graph before run (missing wires, type mismatch, no Output)

## 5. Local runner

- [ ] Topo-sort the DAG
- [ ] Execute nodes in order; pass outputs along edges
- [ ] Implement `Input` (read params), `Sum` (reduce), `Output` (store result)
- [ ] Wire **Start** to run; **Stop** cancels / clears `running`
- [ ] Capture per-node status: pending / running / ok / error

## 6. See the result

- [ ] Show Output value on the node (or a small canvas log panel)
- [ ] Surface run errors in the UI
- [ ] Optional: highlight the active node while running

## Done when

You can: create a flow → place Input + Sum + Output → connect them → enter numbers → Start → see the sum.

- - -

3. catalog.rs — node catalog
1113–1173: CatalogItem, CATALOG, catalog_item
1298–1309: filtered_catalog
Static registry; used by the node menu and painting nodes.

4. icons.rs — icon paint primitives
856–865: Icon
921–927: ControlIcon
946–1071: all paint_* helpers
Pure drawing; no app state.

5. widgets.rs — shared chrome controls
664–732: ButtonStyle, layout helpers
791–854: new_flow_button, text_row, gate_button, flow_row
867–944: action_width, action_button, control_button
593–603: detail_row
Reusable UI atoms used by gate, sidebar, editor, environment.

6. persistence.rs — disk / serde / paths
1482–1591: stamp + Stored* + conversions
1593–1781: dirs, slug, open/create/load/save, timestamps
1463–1480: NodeFlow::persist_project (or keep method on app and call into here)
All I/O and serialization live here.

7. app.rs — shell / routing
69–79, 104–118: NodeFlow + Default
134–193: eframe::App (theme → gate → monitor → env → sidebar/editor)
Thin orchestrator; pages stay elsewhere.

8. pages/gate.rs — project open/create
232–335: project_gate
9. pages/sidebar.rs — flow list
204–230: sidebar
779–789: add_flow
337–358: empty_state (empty canvas CTA; can sit with sidebar or editor)
10. pages/monitor.rs
458–485: monitor_page
11. pages/environment.rs
487–591: environment_page (+ uses detail_row)
12. editor/mod.rs — canvas shell
360–403: editor
405–456: run_bar
605–662: run island helpers
734–777: canvas_controls
Top chrome + canvas host for an open flow.

13. editor/scene.rs — pan/zoom/dots/drag
1338–1461: node_rect, drag_nodes, screen_to_scene, paint_dots, fit_scene_to_canvas, zoom_scene
Scene math and node interaction on the canvas.

14. editor/node_menu.rs — add-node UI
1175–1336: open_node_menu, show_node_menu, node_menu_contents, catalog_row
15. main.rs — entry only
27–37: fn main