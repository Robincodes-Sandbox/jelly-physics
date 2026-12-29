export class GpuView {
    static __wrap(ptr) {
        const obj = Object.create(GpuView.prototype);
        obj.__wbg_ptr = ptr;
        GpuViewFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        GpuViewFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_gpuview_free(ptr, 0);
    }
    /**
     * @returns {string}
     */
    adapter() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_adapter(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Lays host `id`'s gun on world pixel (x, y) at its slew rate within its limits, held until changed; a NaN
     * coordinate drops the point and leaves the gun to the rate `drive` sets.
     * @param {number} id
     * @param {number} x
     * @param {number} y
     */
    aim_at(id, x, y) {
        wasm.gpuview_aim_at(this.__wbg_ptr, id, x, y);
    }
    /**
     * The arc of host `id`'s next shot from `slot` at `power` (`palette` for a matter row taking the page's
     * material): hit (1 or 0), its time s, the end x, y, the world's pixel m and the muzzle speed m/s, then the
     * points a tick apart, x, y in world pixels. Empty for the beam, or with no such row or muzzle.
     * @param {number} id
     * @param {number} slot
     * @param {number} power
     * @param {number} palette
     * @returns {Float32Array}
     */
    aim_preview(id, slot, power, palette) {
        const ret = wasm.gpuview_aim_preview(this.__wbg_ptr, id, slot, power, palette);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * One tick of the beam from world pixel (x, y) aimed `aim_rad` from +x, `power_w` over `diameter_mm`. Returns,
     * as numbers: the rays' count and each ray's x0, y0, x1, y1; the hot cells' count and each one's x, y and share
     * of its melting heat; then the sweep m/s, the energy a square metre J/m², the loose stops this tick, and the
     * ledger since the start: emitted, slab's share, reflected, absorbed by ground, spent melting, conducted away,
     * handed to the engine, left the world, J; melted, charred, kg; absorbed by bodies, J. What the engine took of its share it tallies on
     * the GPU (`take_beam_j`), read where the heat pass is read.
     * @param {number} x
     * @param {number} y
     * @param {number} aim_rad
     * @param {number} power_w
     * @param {number} diameter_mm
     * @returns {Float32Array}
     */
    beam(x, y, aim_rad, power_w, diameter_mm) {
        const ret = wasm.gpuview_beam(this.__wbg_ptr, x, y, aim_rad, power_w, diameter_mm);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The trigger let go: the next press's sweep starts afresh.
     */
    beam_off() {
        wasm.gpuview_beam_off(this.__wbg_ptr);
    }
    /**
     * Frames the last particle copy has been waited on: the GPU is that far behind the ticks asked of it.
     * @returns {number}
     */
    behind() {
        const ret = wasm.gpuview_behind(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Loose bodies stay in front of the liquid beside them instead of taking its tint.
     * @param {boolean} on
     */
    bodies_in_front(on) {
        wasm.gpuview_bodies_in_front(this.__wbg_ptr, on);
    }
    /**
     * A solid `material` drawn as one object that falls and floats: the `w` by `h` world pixels from (x0, y0), y
     * up, rows from the bottom, where `mask` is non-zero. False for anything but a solid, or nothing drawn.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} w
     * @param {number} h
     * @param {Uint8Array} mask
     * @returns {boolean}
     */
    body(material, x0, y0, w, h, mask) {
        const ptr0 = passArray8ToWasm0(mask, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_body(this.__wbg_ptr, material, x0, y0, w, h, ptr0, len0);
        return ret !== 0;
    }
    /**
     * A body's place for a record: its centre of mass in world pixels, and its angle in radians.
     * @param {number} id
     * @returns {Float32Array}
     */
    body_pose(id) {
        const ret = wasm.gpuview_body_pose(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The fastest body, m/s; a point on its rim counts its spin. For the viewer's runaway guard.
     * @returns {number}
     */
    body_speed() {
        const ret = wasm.gpuview_body_speed(this.__wbg_ptr);
        return ret;
    }
    /**
     * For probes: a line per body (id, x and y in pixels, vx, vy m/s, spin rad/s, its edit count and pixels, mass kg and
     * inertia kg m^2), then a line per push the last tick applied (frame, id, the push as measured: x, y, torque, wet
     * faces; the change of velocity and spin it gave: x, y, spin).
     * @returns {string}
     */
    body_trace() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_body_trace(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Versioned, named bubble snapshot. Drawing reads it and never advances it.
     * @returns {string}
     */
    bubbles() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_bubbles(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Releases the snapshot claim when the save dialog closes.
     */
    cancel_setup_snapshot() {
        wasm.gpuview_cancel_setup_snapshot(this.__wbg_ptr);
    }
    /**
     * A shot of gun `gun` (`GpuView::guns`' order) from figure `id`'s near hand along its aim, starting at the first
     * point clear of its own silhouette. Returns that start x, y (world px), the aim (rad from +x, anticlockwise) and
     * the shot's momentum, N s; empty for no figure or one that is not on its feet. The figure takes the recoil.
     * @param {number} id
     * @param {number} gun
     * @returns {Float32Array}
     */
    character_fire(id, gun) {
        const ret = wasm.gpuview_character_fire(this.__wbg_ptr, id, gun);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * What figure `id` is asked to do, held until changed: `move_x` -1 to 1, run, crouch, jump (held; a press is the
     * tick it comes down), the aim at world pixel (aim_x, aim_y) or NaN for none, the trigger. False for no figure.
     * @param {number} id
     * @param {number} move_x
     * @param {boolean} run
     * @param {boolean} crouch
     * @param {boolean} jump
     * @param {number} aim_x
     * @param {number} aim_y
     * @param {boolean} fire
     * @returns {boolean}
     */
    character_intent(id, move_x, run, crouch, jump, aim_x, aim_y, fire) {
        const ret = wasm.gpuview_character_intent(this.__wbg_ptr, id, move_x, run, crouch, jump, aim_x, aim_y, fire);
        return ret !== 0;
    }
    /**
     * Takes figure `id` and its body out; false for no figure.
     * @param {number} id
     * @returns {boolean}
     */
    character_remove(id) {
        const ret = wasm.gpuview_character_remove(this.__wbg_ptr, id);
        return ret !== 0;
    }
    /**
     * A figure at the vehicles' scale (ADR 0107) with its feet in world pixel column x, on the first ground at or
     * below row y (or out of the top of what it is buried in), facing +x for a positive `facing`. Returns its id
     * (its body's), or -1 when there is no room, nothing to stand on, or too many; and -1 until the page has sensed
     * the loose matter lately (`sense`), as it does each frame while a figure is waiting to be put down.
     * @param {number} x
     * @param {number} y
     * @param {number} facing
     * @returns {number}
     */
    character_spawn(x, y, facing) {
        const ret = wasm.gpuview_character_spawn(this.__wbg_ptr, x, y, facing);
        return ret;
    }
    /**
     * Figure `id` now: feet x, y (world px), velocity x, y (m/s), state (0 stand, 1 walk, 2 air, 3 fall, 4 down,
     * 5 get-up), facing, grounded (0/1), the near hand x, y (px), aim (rad from forward), fire (0/1), the fall's
     * lean (rad, + toward +x), falls so far, mass (kg), height (m), height (px). Empty for no figure.
     * @param {number} id
     * @returns {Float32Array}
     */
    character_state(id) {
        const ret = wasm.gpuview_character_state(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Figure `id` and the world, its last tick: health (1 to 0), the hardest change of speed (m/s), the knock its
     * puppet took x, y, the matter's push measured x, y and held x, y, what the ground gave the box x, y, what the
     * grains under it took x, y (all N s), the loose share of its support, the grains' layer (kg), the ground's mean
     * height either side (world px, NaN for none), the bodies' push x, y and the last recoil x, y (N s), the last knock
     * x, y (N s), its tick's change of speed x, y (m/s), the count of knocked ticks and the matter's push the ground
     * bore x, y, what went back to the matter round it x, y and what else the last knock's tick gave the box x, y (N s:
     * the ground and the matter held, `Record::hit_rest_ns`), and what went back to the bed of the push the ground bore
     * x, y (N s, `Record::bed_ns`). Empty for no figure.
     * @param {number} id
     * @returns {Float32Array}
     */
    character_world(id) {
        const ret = wasm.gpuview_character_world(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The figures' ids, in the order they were put down.
     * @returns {Uint32Array}
     */
    characters() {
        const ret = wasm.gpuview_characters(this.__wbg_ptr);
        var v1 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Replaces the figures with those `characters_save` wrote, each where and as it was. Returns their ids, or
     * nothing changed and an empty list for bytes that do not read (another layout, grid or scale), or too many.
     * @param {Uint8Array} bytes
     * @returns {Uint32Array}
     */
    characters_load(bytes) {
        const ptr0 = passArray8ToWasm0(bytes, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_characters_load(this.__wbg_ptr, ptr0, len0);
        var v2 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v2;
    }
    /**
     * The figures as bytes: how many, then each (`Figure::save`). What the player asks of them is not kept.
     * @returns {Uint8Array}
     */
    characters_save() {
        const ret = wasm.gpuview_characters_save(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The charge slider's ends and the launcher's own, g TNT equivalent, as JSON.
     * @returns {string}
     */
    charge_row() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_charge_row(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * With `on`, the air is drawn see-through for a backdrop behind the canvas (`Live::set_clear_air`); false when
     * the canvas cannot blend with the page.
     * @param {boolean} on
     * @returns {boolean}
     */
    clear_air(on) {
        const ret = wasm.gpuview_clear_air(this.__wbg_ptr, on);
        return ret !== 0;
    }
    /**
     * Host `id`'s intent, held until the next: throttle -1 to 1 (a speed demand, reverse below 0), the arm's rate
     * -1 to 1, and an angle to lay the arm to, degrees from its drawn pose (not a number: none, the rate moves it).
     * @param {number} id
     * @param {number} throttle
     * @param {number} lay
     * @param {number} lay_to_deg
     */
    command(id, throttle, lay, lay_to_deg) {
        wasm.gpuview_command(this.__wbg_ptr, id, throttle, lay, lay_to_deg);
    }
    /**
     * The last particle copy `sense` took, five numbers a particle: x, y in world pixels, vx, vy in m/s, material.
     * @returns {Float32Array}
     */
    copy() {
        const ret = wasm.gpuview_copy(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The tick the last copy was asked for at, as `ticks` counts; -1 before the first lands.
     * @returns {number}
     */
    copy_tick() {
        const ret = wasm.gpuview_copy_tick(this.__wbg_ptr);
        return ret;
    }
    /**
     * A view of `scene` at `pixel_size_m` on the canvas, with room for `extra` poured particles. `play_pixel_m` is
     * the play pixel the quality divides: 1.5 cm times the world scale (pixel-game-4#218).
     * @param {HTMLCanvasElement} canvas
     * @param {number} scene
     * @param {number} pixel_size_m
     * @param {number} play_pixel_m
     * @param {number} extra
     * @returns {Promise<GpuView>}
     */
    static create(canvas, scene, pixel_size_m, play_pixel_m, extra) {
        const ret = wasm.gpuview_create(canvas, scene, pixel_size_m, play_pixel_m, extra);
        return ret;
    }
    /**
     * The sandbox stacked `flats` times with an island in each (ADR 0050), drawn one flat behind another.
     * @param {HTMLCanvasElement} canvas
     * @param {number} flats
     * @param {number} pixel_size_m
     * @param {number} play_pixel_m
     * @param {number} extra
     * @returns {Promise<GpuView>}
     */
    static create_flats(canvas, flats, pixel_size_m, play_pixel_m, extra) {
        const ret = wasm.gpuview_create_flats(canvas, flats, pixel_size_m, play_pixel_m, extra);
        return ret;
    }
    /**
     * An empty sandbox sized to `inner_w` by `inner_h` play pixels inside the walls, matching the viewport's aspect.
     * @param {HTMLCanvasElement} canvas
     * @param {number} inner_w
     * @param {number} inner_h
     * @param {number} pixel_size_m
     * @param {number} play_pixel_m
     * @param {number} extra
     * @returns {Promise<GpuView>}
     */
    static create_sandbox(canvas, inner_w, inner_h, pixel_size_m, play_pixel_m, extra) {
        const ret = wasm.gpuview_create_sandbox(canvas, inner_w, inner_h, pixel_size_m, play_pixel_m, extra);
        return ret;
    }
    /**
     * Liquid crossing between the flats (ADR 0050 stage C, the default), or with `on` false each flat on its own.
     * @param {boolean} on
     */
    crossing(on) {
        wasm.gpuview_crossing(this.__wbg_ptr, on);
    }
    /**
     * The flats as one landscape in depth (ADR 0050, the default), or with `on` false as cards one behind another.
     * @param {boolean} on
     */
    depth_look(on) {
        wasm.gpuview_depth_look(this.__wbg_ptr, on);
    }
    /**
     * @param {number} material
     * @returns {number}
     */
    depth_outflow(material) {
        const ret = wasm.gpuview_depth_outflow(this.__wbg_ptr, material);
        return ret >>> 0;
    }
    /**
     * A drawn shape as one falling body (pixel-game-4#513): the mask's rows from the bottom, corner at world pixel
     * (x0, y0). What ground or another body already holds is left out, and the largest piece remaining is the shape,
     * so nothing starts wedged and gets thrown. Loose matter under it is moved aside. None when no piece is left, or
     * there are as many bodies as the engine takes.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} w
     * @param {number} h
     * @param {Uint8Array} mask
     * @returns {number | undefined}
     */
    drawn_body(material, x0, y0, w, h, mask) {
        const ptr0 = passArray8ToWasm0(mask, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_drawn_body(this.__wbg_ptr, material, x0, y0, w, h, ptr0, len0);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * The driver's commands for vehicle `id`, each -1 to 1 and held: throttle (a speed demand, reverse below 0)
     * and the gun's elevation rate.
     * @param {number} id
     * @param {number} throttle
     * @param {number} elevate
     */
    drive(id, throttle, elevate) {
        wasm.gpuview_drive(this.__wbg_ptr, id, throttle, elevate);
    }
    /**
     * @returns {boolean}
     */
    entities_active() {
        const ret = wasm.gpuview_entities_active(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * The entity layer runs on the 2D viewer's single terrain grid.
     * @returns {boolean}
     */
    entities_supported() {
        const ret = wasm.gpuview_entities_supported(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * How many blobs there are.
     * @returns {number}
     */
    entity_count() {
        const ret = wasm.gpuview_entity_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Version 1 medium probe: immersion, skin °C, burning, fuel s, measured force N (x, y), squash normal (x, y).
     * @param {number} id
     * @returns {Float32Array}
     */
    entity_medium_v1(id) {
        const ret = wasm.gpuview_entity_medium_v1(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Version 1 probe row: centre px (x, y), velocity m/s (x, y), radius px, angle rad, squash, grounded (0 or 1).
     * @param {number} id
     * @returns {Float32Array}
     */
    entity_pose_v1(id) {
        const ret = wasm.gpuview_entity_pose_v1(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Version 1 profile: density kg/m³, bounce, hop height in radii, social drive, swimming and RGB.
     * @param {number} id
     * @returns {Float32Array}
     */
    entity_profile_v1(id) {
        const ret = wasm.gpuview_entity_profile_v1(this.__wbg_ptr, id);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} id
     * @returns {number | undefined}
     */
    entity_shape(id) {
        const ret = wasm.gpuview_entity_shape(this.__wbg_ptr, id);
        return ret === 0xFFFFFF ? undefined : ret;
    }
    /**
     * Takes out ground and matter over world pixels x0..x1, y0..y1, as the CPU's `Erase`.
     * @param {number} x0
     * @param {number} y0
     * @param {number} x1
     * @param {number} y1
     */
    erase(x0, y0, x1, y1) {
        wasm.gpuview_erase(this.__wbg_ptr, x0, y0, x1, y1);
    }
    /**
     * With `on`, the eraser cuts what it crosses out of a loose body, as it does a pinned one, and its pieces fall on
     * their own. Without, a loose body goes whole when its centre is erased and is untouched otherwise.
     * @param {boolean} on
     */
    eraser_cuts_bodies(on) {
        wasm.gpuview_eraser_cuts_bodies(this.__wbg_ptr, on);
    }
    /**
     * True while energetic materials exist in the world or any blast/burn/heave/spark is active.
     * @returns {boolean}
     */
    explosives_busy() {
        const ret = wasm.gpuview_explosives_busy(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * JSON telemetry counters for automated testing & diagnostics.
     * @returns {string}
     */
    explosives_stats() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_explosives_stats(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The exposure the picture is drawn at, in stops, as of a frame or two ago; 0 with HDR off.
     * @returns {number}
     */
    exposure_ev() {
        const ret = wasm.gpuview_exposure_ev(this.__wbg_ptr);
        return ret;
    }
    /**
     * Why the device can no longer be used, once it can't.
     * @returns {string | undefined}
     */
    failed() {
        const ret = wasm.gpuview_failed(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getStringFromWasm0(ret[0], ret[1]);
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * A shot of gun `gun` from world pixel (x, y) aimed `aim_rad` from +x, anticlockwise. Returns its momentum, N s.
     * @param {number} gun
     * @param {number} x
     * @param {number} y
     * @param {number} aim_rad
     * @returns {number}
     */
    fire(gun, x, y, aim_rad) {
        const ret = wasm.gpuview_fire(this.__wbg_ptr, gun, x, y, aim_rad);
        return ret;
    }
    /**
     * Flats in the view.
     * @returns {number}
     */
    flats() {
        const ret = wasm.gpuview_flats(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * One game step, one engine tick long, of everything in flight. Returns, as numbers: the rounds and grenades in
     * flight after it; x, y, fuse, heading rad and what it is (0 a grenade in flight, 1 a rocket coasting, 2 a rocket
     * burning, 3 a grenade seated in what it struck) of each grenade; then a record per round flown (1, id, mass kg, x0, y0, speed at
     * the start m/s, ricochet 0 or 1, done 0 or 1, then n and the n numbers of its strike: x, y, vx, vy, and six
     * an event, as `jp_play::Strike::floats`) per burst (2, x, y, 11, then its charge's energy, bonds, throw, heat and air
     * J, cells broken, kg moved, the throw m/s, the crater's reach m loose pixels thrown and fragment kinetic J) and per muzzle blast (3, x, y, aim rad, n, then n numbers of events).
     * The strikes' puffs (a crater's fines, a muzzle's smoke) go into the engine's air for the next tick too.
     * @returns {Float32Array}
     */
    fly() {
        const ret = wasm.gpuview_fly(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * `ticks` ticks with the pointer at (x, y) in canvas pixels from the top left, pouring `width_px` world pixels
     * wide of `material` or pushing, then one picture. The pour is the hose (ADR 0051) aimed `aim_rad` from straight
     * down at `pressure_pa`; zero for both is the tap.
     * @param {number} ticks
     * @param {number} x
     * @param {number} y
     * @param {boolean} pour
     * @param {boolean} push
     * @param {number} width_px
     * @param {number} material
     * @param {number} aim_rad
     * @param {number} pressure_pa
     */
    frame(ticks, x, y, pour, push, width_px, material, aim_rad, pressure_pa) {
        const ret = wasm.gpuview_frame(this.__wbg_ptr, ticks, x, y, pour, push, width_px, material, aim_rad, pressure_pa);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * As `frame` with the CPU's pour of `material`, `width` world pixels from (x, y), y up, while `pour` is set;
     * without a canvas,
     * a copy of the particles is asked for after the ticks.
     * @param {number} ticks
     * @param {number} x
     * @param {number} y
     * @param {number} width
     * @param {number} rows_per_s
     * @param {boolean} pour
     * @param {number} material
     */
    frame_rows(ticks, x, y, width, rows_per_s, pour, material) {
        const ret = wasm.gpuview_frame_rows(this.__wbg_ptr, ticks, x, y, width, rows_per_s, pour, material);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * How full the particle store is, 0 to 1, counted a few frames behind and never under.
     * @returns {number}
     */
    fullness() {
        const ret = wasm.gpuview_fullness(this.__wbg_ptr);
        return ret;
    }
    /**
     * No seats, real time: every host the page's again.
     */
    game_clear() {
        wasm.gpuview_game_clear(this.__wbg_ptr);
    }
    /**
     * The CPU's error, m (data/match.toml `[cpu] spread_m`): for every CPU seated and those seated after.
     * @param {number} spread_m
     */
    game_cpu_error(spread_m) {
        wasm.gpuview_game_cpu_error(this.__wbg_ptr, spread_m);
    }
    /**
     * What a figure's body id is added to for its host id in the game (jp-play `control::FIGURE_HOST`).
     * @returns {number}
     */
    game_figure_host() {
        const ret = wasm.gpuview_game_figure_host(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Plays in turns (`turns`) or real time from the start, the seats kept.
     * @param {boolean} turns
     */
    game_mode(turns) {
        wasm.gpuview_game_mode(this.__wbg_ptr, turns);
    }
    /**
     * Seats host `id` (a vehicle's id, or `game_figure_host()` plus a figure's) on `team` (0 neutral: no turns, no
     * one's target) as the CPU's (`cpu`) or the player's, its mass now its whole. False with no such host.
     * @param {number} id
     * @param {boolean} cpu
     * @param {number} team
     * @returns {boolean}
     */
    game_seat(id, cpu, team) {
        const ret = wasm.gpuview_game_seat(this.__wbg_ptr, id, cpu, team);
        return ret !== 0;
    }
    /**
     * Starts the game's one stream of draws (pixel-game-4#17) at `seed`: a seeded run draws every spread, fragment
     * and spark the same.
     * @param {number} seed
     */
    game_seed(seed) {
        wasm.gpuview_game_seed(this.__wbg_ptr, seed);
    }
    /**
     * The game as JSON (jp-play `Game::json`): mode, phase, whose turn, the seats' health and the CPU's record, the
     * turns played and where the shots came down.
     * @returns {string}
     */
    game_state() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_game_state(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * One engine tick of the game: the seats read from the bodies, the phase moved on, and every seat's intent, as
     * host id then its `INTENT_FLOATS` numbers, for the page to apply. Empty with no seats.
     * @returns {Float32Array}
     */
    game_tick() {
        const ret = wasm.gpuview_game_tick(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Sizes the game's maps to the world, `w` by `h` pixels, and clears what is in flight; the draws run on.
     * @param {number} w
     * @param {number} h
     */
    game_world(w, h) {
        wasm.gpuview_game_world(this.__wbg_ptr, w, h);
    }
    /**
     * Per intact cube: chamber centre x, top y, half-width, internal flow tilt and bow, fill fraction, and whether fixed terrain pins it.
     * @returns {Float32Array}
     */
    gelatin_fluid_state() {
        const ret = wasm.gpuview_gelatin_fluid_state(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Current solver liquids, by stable material table id.
     * @returns {Uint16Array}
     */
    gelatin_liquids() {
        const ret = wasm.gpuview_gelatin_liquids(this.__wbg_ptr);
        var v1 = getArrayU16FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 2, 2);
        return v1;
    }
    /**
     * The backdrop lens takes the same rounded outline as the matter stamp, in world pixels.
     * The first value is the number of points per cube, followed by the packed outlines.
     * @returns {Float32Array}
     */
    gelatin_outlines() {
        const ret = wasm.gpuview_gelatin_outlines(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Probe: a row per intact cube (centre, area and rest area, strain, fill and outline), then burst counters.
     * @returns {Float32Array}
     */
    gelatin_state() {
        const ret = wasm.gpuview_gelatin_state(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Loose-ground planting requests a particle copy only while this is true.
     * @returns {boolean}
     */
    growth_needs_sense() {
        const ret = wasm.gpuview_growth_needs_sense(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Plant count, burning count, and total growth stage. Used by the viewer's deterministic checks.
     * @returns {Uint32Array}
     */
    growth_state() {
        const ret = wasm.gpuview_growth_state(this.__wbg_ptr);
        var v1 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The guns from `data/guns.toml` as JSON: name, rate, pellets and the fuse where there is one.
     * @returns {string}
     */
    guns() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_guns(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * True when the next FX drain has events to send to the viewer.
     * @returns {boolean}
     */
    has_explosive_fx() {
        const ret = wasm.gpuview_has_explosive_fx(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * The hold since the layout, as numbers: detaches run, bodies made, ground pixels that fell, of them into bodies,
     * their mass as ground kg, of it into bodies; grains placed, their mass as the ground they came from kg, grains
     * refused; pixels searched, searches left undecided; then the bodies made still in the world and their mass kg
     * now, and the bodies of any kind in the world.
     * @returns {Float64Array}
     */
    hold_ledger() {
        const ret = wasm.gpuview_hold_ledger(this.__wbg_ptr);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * Takes the world as it stands for an undo step, blobs included. Unlike `request_setup_snapshot` it is never
     * refused: the copy has a buffer of its own, so a press can always be undone by itself.
     * @returns {HeldSetup}
     */
    hold_setup() {
        const ret = wasm.gpuview_hold_setup(this.__wbg_ptr);
        return HeldSetup.__wrap(ret);
    }
    /**
     * Whether `material`'s grains hold pore water, so the water-content bar applies to them.
     * @param {number} material
     * @returns {boolean}
     */
    holds_water(material) {
        const ret = wasm.gpuview_holds_water(this.__wbg_ptr, material);
        return ret !== 0;
    }
    /**
     * The hose's pressures, Pa, for a nozzle `width_px` wide: water's at its slowest and fastest jet (ADR 0051).
     * @param {number} width_px
     * @returns {Float32Array}
     */
    hose_range(width_px) {
        const ret = wasm.gpuview_hose_range(this.__wbg_ptr, width_px);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * The exit speed, m/s, of `material` from the hose at `pressure_pa` through a nozzle `width_px` wide.
     * @param {number} pressure_pa
     * @param {number} material
     * @param {number} width_px
     * @returns {number}
     */
    hose_speed(pressure_pa, material, width_px) {
        const ret = wasm.gpuview_hose_speed(this.__wbg_ptr, pressure_pa, material, width_px);
        return ret;
    }
    /**
     * The laser's row as JSON: power W and diameter mm, the defaults and the sliders' ends.
     * @returns {string}
     */
    laser_row() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_laser_row(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Lays layout `name` (`data/layouts/`) into the world, fitted to the sandbox: its ground fixed and held, its
     * loose matter at rest. False for no such layout.
     * @param {string} name
     * @returns {boolean}
     */
    layout(name) {
        const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_layout(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    /**
     * The fire brush over the next frame's ticks (ADR 0074): fire pixels lit in the air at (x, y) in canvas pixels
     * from the top left, `width_px` world pixels across. Fuel they touch burns and spreads them; held like `warm`.
     * @param {number} x
     * @param {number} y
     * @param {number} width_px
     */
    light(x, y, width_px) {
        wasm.gpuview_light(this.__wbg_ptr, x, y, width_px);
    }
    /**
     * Shared liquid trail for an overlay fragment, sampled on the game's fixed tick.
     * @param {number} x0
     * @param {number} y0
     * @param {number} x1
     * @param {number} y1
     * @param {number} diameter_m
     */
    liquid_trail(x0, y0, x1, y1, diameter_m) {
        wasm.gpuview_liquid_trail(this.__wbg_ptr, x0, y0, x1, y1, diameter_m);
    }
    /**
     * Restores a `JPS1` binary setup snapshot (terrain, rigid bodies, GPU particles + heat/wetness) into this view.
     * @param {Uint8Array} bytes
     * @returns {string}
     */
    load_setup_snapshot(bytes) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passArray8ToWasm0(bytes, wasm.__wbindgen_malloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.gpuview_load_setup_snapshot(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * What host `id` carries (data/mounts.toml), as JSON for its mount: see jp-play `mounts::json`.
     * @param {number} id
     * @returns {string}
     */
    loadout(id) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_loadout(this.__wbg_ptr, id);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * What host kind `kind` carries (data/mounts.toml), as `loadout`'s JSON: a figure's hand, which is no vehicle.
     * @param {string} kind
     * @returns {string}
     */
    loadout_of(kind) {
        let deferred2_0;
        let deferred2_1;
        try {
            const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.gpuview_loadout_of(this.__wbg_ptr, ptr0, len0);
            deferred2_0 = ret[0];
            deferred2_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * A grenade set at rest at world pixel (x, y) with `fuse_s` to go.
     * @param {number} x
     * @param {number} y
     * @param {number} fuse_s
     */
    lob(x, y, fuse_s) {
        wasm.gpuview_lob(this.__wbg_ptr, x, y, fuse_s);
    }
    /**
     * Destroys the device, to try the viewer's fallback.
     */
    lose() {
        wasm.gpuview_lose(this.__wbg_ptr);
    }
    /**
     * A machine of `kind` with the middle of its wheels at world pixel x, standing on the ground surface at pixel row
     * y, facing +x for a positive `facing`. Returns its id, or -1 with no such kind or if it did not fit.
     * @param {string} kind
     * @param {number} x
     * @param {number} y
     * @param {number} facing
     * @returns {number}
     */
    machine(kind, x, y, facing) {
        const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_machine(this.__wbg_ptr, ptr0, len0, x, y, facing);
        return ret;
    }
    /**
     * The machine kinds data/machines.toml has, as a JSON array of names.
     * @returns {string}
     */
    machine_kinds() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_machine_kinds(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The machines in the world as JSON, for the page and the checks: id, the intent, the drive's pull, N, each
     * wheel's turn on the chassis, rad/s, each weld's load, N, how many welds and how many broken, and the arm's
     * ordered and actual angles, degrees (null without an arm), the body ids of the parts whose welds broke, and the
     * wheels' grip on loose ground last tick, N (ADR 0114); the bucket's tilt as the arm's, and the boom's and the
     * bucket's servo torques, N m the slice's (pixel-game-4#301); and
     * the bucket's frame, [x, y, cos, sin, w, h, its pixels]: its mask's corner, world px, and its box, px.
     * @returns {string}
     */
    machines() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_machines(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The material at world pixel (x, y) as the game sees it (ground, else the loose matter of the last copy), 0 for
     * empty or outside: what a piece meets, for its drag, buoyancy, bounce and cooling (pixel-game-4#206).
     * @param {number} x
     * @param {number} y
     * @returns {number}
     */
    material_at(x, y) {
        const ret = wasm.gpuview_material_at(this.__wbg_ptr, x, y);
        return ret;
    }
    /**
     * Material names, families, restitution and colours as JSON, for the page's chips and its tool bar.
     * @returns {string}
     */
    materials() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_materials(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {Float32Array}
     */
    mounts() {
        const ret = wasm.gpuview_mounts(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {string}
     */
    objects() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_objects(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Per world pixel, rows from the bottom: 0 empty, 1 ground, 2 grains, 3 liquid.
     * @returns {Uint8Array}
     */
    occupancy() {
        const ret = wasm.gpuview_occupancy(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The wave maker (pixel-game-4#252): a solid `material` as a driven body, the `w` by `h` world pixels from (x0, y0),
     * sliding along x by `stroke_px` either way of there on a sine of `period_s`. Nothing moves it; to the matter it is
     * infinitely heavy. False for anything but a solid or a period that is not above zero.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} w
     * @param {number} h
     * @param {number} stroke_px
     * @param {number} period_s
     * @returns {boolean}
     */
    paddle(material, x0, y0, w, h, stroke_px, period_s) {
        const ret = wasm.gpuview_paddle(this.__wbg_ptr, material, x0, y0, w, h, stroke_px, period_s);
        return ret !== 0;
    }
    /**
     * `material` over world pixels x0..x1, y0..y1, y up, ends exclusive, as the CPU's `Fill`: a solid becomes fixed
     * ground, a liquid or a grain the solver takes is placed at rest.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} x1
     * @param {number} y1
     */
    paint(material, x0, y0, x1, y1) {
        wasm.gpuview_paint(this.__wbg_ptr, material, x0, y0, x1, y1);
    }
    /**
     * Stamps a hollow fixed-ground pressure vessel (`0` Ring, `1` Box, `2` Cup) at canvas `(x, y)`
     * with outer radius `radius_px` and wall thickness `wall_px`.
     * @param {number} shape
     * @param {number} material
     * @param {number} x
     * @param {number} y
     * @param {number} radius_px
     * @param {number} wall_px
     * @returns {number}
     */
    paint_vessel(shape, material, x, y, radius_px, wall_px) {
        const ret = wasm.gpuview_paint_vessel(this.__wbg_ptr, shape, material, x, y, radius_px, wall_px);
        return ret >>> 0;
    }
    /**
     * Stamps a hollow fixed-ground vessel in world pixels (y up), for scripted tests and presets.
     * @param {number} shape
     * @param {number} material
     * @param {number} wx
     * @param {number} wy
     * @param {number} radius_px
     * @param {number} wall_px
     * @returns {number}
     */
    paint_vessel_world(shape, material, wx, wy, radius_px, wall_px) {
        const ret = wasm.gpuview_paint_vessel_world(this.__wbg_ptr, shape, material, wx, wy, radius_px, wall_px);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    particles() {
        const ret = wasm.gpuview_particles(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The last picture, RGBA rows from the top, the view's width by height.
     * @returns {Uint8Array}
     */
    picture() {
        const ret = wasm.gpuview_picture(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    picture_tick() {
        const ret = wasm.gpuview_picture_tick(this.__wbg_ptr);
        return ret;
    }
    /**
     * At the cursor, plant a tree (0), grass (1), or drop a rock pillar (2).
     * @param {number} kind
     * @param {number} x
     * @param {number} y
     * @returns {boolean}
     */
    place_growth(kind, x, y) {
        const ret = wasm.gpuview_place_growth(this.__wbg_ptr, kind, x, y);
        return ret !== 0;
    }
    /**
     * @param {number} kind
     * @param {number} x
     * @param {number} y
     * @returns {boolean}
     */
    place_growth_world(kind, x, y) {
        const ret = wasm.gpuview_place_growth_world(this.__wbg_ptr, kind, x, y);
        return ret !== 0;
    }
    /**
     * Fills the empty pixels of a round brush, `width_px` across, along canvas (x0, y0) to (x1, y1) with `material` at
     * rest: how a paused world is poured into. Shown by the next `tick_held`. Returns how many pixels were filled.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} x1
     * @param {number} y1
     * @param {number} width_px
     * @returns {number}
     */
    place_paused(material, x0, y0, x1, y1, width_px) {
        const ret = wasm.gpuview_place_paused(this.__wbg_ptr, material, x0, y0, x1, y1, width_px);
        return ret >>> 0;
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} w
     * @param {number} h
     * @param {number} material
     * @param {boolean} pinned
     * @returns {number | undefined}
     */
    platform(x, y, w, h, material, pinned) {
        const ret = wasm.gpuview_platform(this.__wbg_ptr, x, y, w, h, material, pinned);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * The player's intent for host `id` (jp-play `Intent::floats`: throttle along the hull, lay, aim x, y, trigger,
     * weapon slot, power, jump, steer) as the game lets it act now: held when it is not its turn.
     * @param {number} id
     * @param {Float32Array} floats
     * @returns {Float32Array}
     */
    player_input(id, floats) {
        const ptr0 = passArrayF32ToWasm0(floats, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.gpuview_player_input(this.__wbg_ptr, id, ptr0, len0);
        var v2 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v2;
    }
    /**
     * The picture of the ticks run so far; the heat tool's and the fire brush's holds end with it.
     */
    present() {
        const ret = wasm.gpuview_present(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @returns {number}
     */
    props_broken() {
        const ret = wasm.gpuview_props_broken(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The test range's mount (data/mounts.toml `range`: the turret's stand with the row's own lay limits), put down as
     * `turret` is. For checks that fire steeper than the game turret lays; the game never places one.
     * @param {number} x
     * @param {number} y
     * @param {number} facing
     * @returns {number}
     */
    range_mount(x, y, facing) {
        const ret = wasm.gpuview_range_mount(this.__wbg_ptr, x, y, facing);
        return ret;
    }
    /**
     * How many sprayed particles and chips the solver has refused since the start.
     * @returns {number}
     */
    refused() {
        const ret = wasm.gpuview_refused(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Removes vehicle `id` and all its parts.
     * @param {number} id
     */
    remove_vehicle(id) {
        wasm.gpuview_remove_vehicle(this.__wbg_ptr, id);
    }
    /**
     * @returns {number}
     */
    remove_walls() {
        const ret = wasm.gpuview_remove_walls(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * For probes (pixel-game-4#153): asks for a copy of the particles for `take_pore`; false while one is in flight.
     * @returns {boolean}
     */
    request_pore() {
        const ret = wasm.gpuview_request_pore(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Asks for the particles as they stand after the ticks run so far, for `take_print` (ADR 0049); false while an
     * earlier copy is on its way. Not on the side-by-side page, whose pictures use the same copy.
     * @returns {boolean}
     */
    request_print() {
        const ret = wasm.gpuview_request_print(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Requests a bit-exact snapshot of terrain, bodies, particles and heat state at the current tick.
     * @returns {boolean}
     */
    request_setup_snapshot() {
        const ret = wasm.gpuview_request_setup_snapshot(this.__wbg_ptr);
        return ret !== 0;
    }
    reset() {
        wasm.gpuview_reset(this.__wbg_ptr);
    }
    /**
     * @param {number} width
     * @param {number} height
     */
    resize(width, height) {
        wasm.gpuview_resize(this.__wbg_ptr, width, height);
    }
    /**
     * Puts back the blobs an undo step holds, after its bytes went through `load_setup_snapshot`.
     * @param {HeldSetup} held
     */
    return_held_blobs(held) {
        _assertClass(held, HeldSetup);
        wasm.gpuview_return_held_blobs(this.__wbg_ptr, held.__wbg_ptr);
    }
    /**
     * @returns {Float32Array}
     */
    robot_state() {
        const ret = wasm.gpuview_robot_state(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Cover the separate foreground artwork at the same height as the banks either side
     * of the sprite. Reuse the last contact sample, without another readback.
     * @returns {Float32Array}
     */
    runner_cover() {
        const ret = wasm.gpuview_runner_cover(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {boolean}
     */
    runner_events_ready() {
        const ret = wasm.gpuview_runner_events_ready(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Recent endpoints for the workshop probe, including shots that finished inside the tick.
     * @returns {Float32Array}
     */
    runner_fx() {
        const ret = wasm.gpuview_runner_fx(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} material
     */
    runner_hose(material) {
        wasm.gpuview_runner_hose(this.__wbg_ptr, material);
    }
    /**
     * @param {number} pressure_pa
     */
    runner_hose_pressure(pressure_pa) {
        wasm.gpuview_runner_hose_pressure(this.__wbg_ptr, pressure_pa);
    }
    /**
     * @param {number} axis
     * @param {boolean} jump
     * @param {boolean} duck
     * @param {number} x
     * @param {number} y
     * @param {boolean} trigger
     * @param {number} slot
     */
    runner_input(axis, jump, duck, x, y, trigger, slot) {
        wasm.gpuview_runner_input(this.__wbg_ptr, axis, jump, duck, x, y, trigger, slot);
    }
    /**
     * @returns {Float64Array}
     */
    runner_ledger_v1() {
        const ret = wasm.gpuview_runner_ledger_v1(this.__wbg_ptr);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * v1: id, slot, world px, kg, m/s, age s, rotation rad, contact countdown s.
     * @returns {Float32Array}
     */
    runner_objects_v1() {
        const ret = wasm.gpuview_runner_objects_v1(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * v1: start xy, end xy, slot (zero for fragments), remaining brightness, hit, deflection.
     * @returns {Float32Array}
     */
    runner_paths_v1() {
        const ret = wasm.gpuview_runner_paths_v1(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} material
     * @returns {boolean}
     */
    runner_pourable(material) {
        const ret = wasm.gpuview_runner_pourable(this.__wbg_ptr, material);
        return ret !== 0;
    }
    /**
     * @returns {Float32Array}
     */
    runner_state() {
        const ret = wasm.gpuview_runner_state(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {boolean} held
     */
    runner_swim(held) {
        wasm.gpuview_runner_swim(this.__wbg_ptr, held);
    }
    /**
     * v1: live liquid wakes.
     * @returns {Float32Array}
     */
    runner_wakes_v1() {
        const ret = wasm.gpuview_runner_wakes_v1(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Simulated seconds since the start or the last reset.
     * @returns {number}
     */
    seconds() {
        const ret = wasm.gpuview_seconds(this.__wbg_ptr);
        return ret;
    }
    /**
     * Asks for a particle copy and folds in one that has landed; once a frame keeps the loose map a few frames old.
     */
    sense() {
        wasm.gpuview_sense(this.__wbg_ptr);
    }
    /**
     * The charge every fused gun that carries one goes off with, g TNT equivalent; zero or less, each gun's own.
     * @param {number} g
     */
    set_charge(g) {
        wasm.gpuview_set_charge(this.__wbg_ptr, g);
    }
    /**
     * @param {number} id
     * @param {number} drive
     * @param {number} strength
     * @param {boolean} cycle
     * @returns {boolean}
     */
    set_drive(id, drive, strength, cycle) {
        const ret = wasm.gpuview_set_drive(this.__wbg_ptr, id, drive, strength, cycle);
        return ret !== 0;
    }
    /**
     * The flat the pointer's tools act on, 0 the front.
     * @param {number} flat
     */
    set_flat(flat) {
        wasm.gpuview_set_flat(this.__wbg_ptr, flat);
    }
    /**
     * Hold particles and rigid bodies frozen in place while keeping placement and shimmer clock live.
     * @param {boolean} on
     */
    set_hold_matter(on) {
        wasm.gpuview_set_hold_matter(this.__wbg_ptr, on);
    }
    /**
     * Leaves a hose running at canvas (x, y), `width_px` world pixels wide, beside whatever the pointer does
     * (pixel-game-4#513), or moves and re-aims the one there. False for a material it cannot spray.
     * @param {number} x
     * @param {number} y
     * @param {number} width_px
     * @param {number} material
     * @param {number} aim_rad
     * @param {number} pressure_pa
     * @returns {boolean}
     */
    set_hose(x, y, width_px, material, aim_rad, pressure_pa) {
        const ret = wasm.gpuview_set_hose(this.__wbg_ptr, x, y, width_px, material, aim_rad, pressure_pa);
        return ret !== 0;
    }
    /**
     * The sun on the picture (ADR 0076, `Live::set_lighting`), on by default; the CPU viewer's `jp_light`.
     * @param {boolean} on
     */
    set_lighting(on) {
        wasm.gpuview_set_lighting(this.__wbg_ptr, on);
    }
    /**
     * What the picture shows over the matter (ADR 0074): 0 nothing, 1 its temperature, 2 its pressure. The same call
     * as the CPU viewer's `jp_overlay`.
     * @param {number} kind
     */
    set_overlay(kind) {
        wasm.gpuview_set_overlay(this.__wbg_ptr, kind);
    }
    /**
     * Matched pour controls for the depth regression check.
     * @param {boolean} on
     */
    set_pour_depth(on) {
        wasm.gpuview_set_pour_depth(this.__wbg_ptr, on);
    }
    /**
     * Settle mode on or off from the next tick (settings.toml `[settle_mode]`), the water's lapping with it.
     * @param {boolean} on
     */
    set_settle_mode(on) {
        wasm.gpuview_set_settle_mode(this.__wbg_ptr, on);
    }
    /**
     * Smoothing of the stepped edges on screen (ADR 0079, `Live::set_smoothing`), on by default.
     * @param {boolean} on
     */
    set_smoothing(on) {
        wasm.gpuview_set_smoothing(this.__wbg_ptr, on);
    }
    /**
     * One smoothing rule by number (`Smoothing`: 0 off, 1 corners, 2 slopes, 3 contours), the viewer's `?aa=`.
     * @param {number} rule
     */
    set_smoothing_rule(rule) {
        wasm.gpuview_set_smoothing_rule(this.__wbg_ptr, rule);
    }
    /**
     * The temperature C every particle spawned from now on takes (the page's temperature bar, pixel-game-4#198); NaN
     * for each row's own. Held to the heat tool's range; not to the row's form, which changes phase on arrival.
     * @param {number} c
     */
    set_spawn_temperature(c) {
        wasm.gpuview_set_spawn_temperature(this.__wbg_ptr, c);
    }
    /**
     * HDR and auto exposure (pixel-game-4#195, `Live::set_tonemap`): 0 off, the default, 1 ACES fitted, 2 AgX.
     * @param {number} curve
     */
    set_tonemap(curve) {
        wasm.gpuview_set_tonemap(this.__wbg_ptr, curve);
    }
    /**
     * The saturation S, 0 dry to 1 full, that sand, soil and every row holding pore water spawn at from now on
     * (pixel-game-4#153, the page's water-content bar). The water is new, held in the grains' pores.
     * @param {number} s
     */
    set_wetness(s) {
        wasm.gpuview_set_wetness(this.__wbg_ptr, s);
    }
    /**
     * The regions holding matter as numbers: on the full sim, settling, asleep, then the youngest awake region's age
     * in seconds (-1 with none awake), and 1 when settled.
     * @returns {Float32Array}
     */
    settle_counts() {
        const ret = wasm.gpuview_settle_counts(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Seconds since anything holding matter was last disturbed (the youngest 8 px region's age).
     * @returns {number}
     */
    settle_since_s() {
        const ret = wasm.gpuview_settle_since_s(this.__wbg_ptr);
        return ret;
    }
    /**
     * Whether nothing holding matter is awake: at rest until something disturbs it. From the last readback.
     * @returns {boolean}
     */
    settled() {
        const ret = wasm.gpuview_settled(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Human-readable JSON summary of the current world state (stored alongside the binary setup snapshot on disk).
     * @returns {string}
     */
    setup_summary() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_setup_summary(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Spawns `material` over the `w` by `h` world pixels from (x0, y0), y up, rows from the bottom, where `mask` is
     * non-zero: packed to `c_centre` at the distance-transform peak and `c_edge` at the edge (shares 0 to 1 of the
     * row's loose-to-dense range), at `t_centre` and `t_edge` C (NaN for the spawn temperature), hung as held
     * ground or dropped. Returns a JSON report: what it made, the particles and pixels, the mass kg against the
     * density integral's, the densities and temperatures it used after clamping.
     * @param {number} material
     * @param {number} x0
     * @param {number} y0
     * @param {number} w
     * @param {number} h
     * @param {Uint8Array} mask
     * @param {number} c_centre
     * @param {number} c_edge
     * @param {number} t_centre
     * @param {number} t_edge
     * @param {boolean} hang
     * @returns {string}
     */
    shape(material, x0, y0, w, h, mask, c_centre, c_edge, t_centre, t_edge, hang) {
        let deferred2_0;
        let deferred2_1;
        try {
            const ptr0 = passArray8ToWasm0(mask, wasm.__wbindgen_malloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.gpuview_shape(this.__wbg_ptr, material, x0, y0, w, h, ptr0, len0, c_centre, c_edge, t_centre, t_edge, hang);
            deferred2_0 = ret[0];
            deferred2_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * The shape panel's facts about `material` (`jp_sim::shape::panel`), "null" for no such row.
     * @param {number} material
     * @returns {string}
     */
    shape_info(material) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_shape_info(this.__wbg_ptr, material);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Spark / Detonator tool at canvas pixels `(x, y)` (top-left origin), `width_px` world pixels across.
     * Lights gunpowder fuses & thermite, and triggers C4 & nitroglycerin cleanly without drowning builds in lava.
     * @param {number} x
     * @param {number} y
     * @param {number} width_px
     */
    spark(x, y, width_px) {
        wasm.gpuview_spark(this.__wbg_ptr, x, y, width_px);
    }
    /**
     * Spark directly in world pixels `(wx, wy)` (y up), for scripted tests & probes.
     * @param {number} wx
     * @param {number} wy
     * @param {number} radius_px
     */
    spark_world(wx, wy, radius_px) {
        wasm.gpuview_spark_world(this.__wbg_ptr, wx, wy, radius_px);
    }
    /**
     * Put a blob's centre in empty space at world pixel (x, y), with y up. None if occupied or at capacity.
     * @param {number} x
     * @param {number} y
     * @returns {number | undefined}
     */
    spawn_blob(x, y) {
        const ret = wasm.gpuview_spawn_blob(this.__wbg_ptr, x, y);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * Place an individual with circle, cube, triangle or pentagon outline (0 through 3).
     * @param {number} x
     * @param {number} y
     * @param {number} size
     * @param {number} palette
     * @param {number} shape
     * @param {number | null} [pressure]
     * @returns {number | undefined}
     */
    spawn_blob_shape(x, y, size, palette, shape, pressure) {
        const ret = wasm.gpuview_spawn_blob_shape(this.__wbg_ptr, x, y, size, palette, shape, isLikeNone(pressure) ? Number.MAX_SAFE_INTEGER : Math.fround(pressure));
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * Place an individual. Size is 0 small, 1 medium or 2 large; palette is 0 green, 1 varied.
     * @param {number} x
     * @param {number} y
     * @param {number} size
     * @param {number} palette
     * @returns {number | undefined}
     */
    spawn_blob_variant(x, y, size, palette) {
        const ret = wasm.gpuview_spawn_blob_variant(this.__wbg_ptr, x, y, size, palette);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * Place a sealed, liquid-filled square in open space, world pixels with y up.
     * @param {number} x
     * @param {number} y
     * @param {number} fill
     * @returns {number | undefined}
     */
    spawn_gelatin(x, y, fill) {
        const ret = wasm.gpuview_spawn_gelatin(this.__wbg_ptr, x, y, fill);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * As `spawn_gelatin`, with a small, medium or large square (size 0, 1 or 2).
     * @param {number} x
     * @param {number} y
     * @param {number} fill
     * @param {number} size
     * @returns {number | undefined}
     */
    spawn_gelatin_sized(x, y, fill, size) {
        const ret = wasm.gpuview_spawn_gelatin_sized(this.__wbg_ptr, x, y, fill, size);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * What the temperature bar needs for `material`, as JSON `{"lo":C,"hi":C,"def":C,"melt":C|null,"freezes":bool,
     * "boil":C|null}`: the range it can set, what the row spawns at, and where it changes phase.
     * @param {number} material
     * @returns {string}
     */
    spawn_marks(material) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_spawn_marks(this.__wbg_ptr, material);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Place a free crate (0) or barrel (1), with its centre in world pixels.
     * @param {number} kind
     * @param {number} x
     * @param {number} y
     * @returns {number | undefined}
     */
    spawn_prop(kind, x, y) {
        const ret = wasm.gpuview_spawn_prop(this.__wbg_ptr, kind, x, y);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * @param {number} kind
     * @param {number} x
     * @param {number} y
     * @returns {number | undefined}
     */
    spawn_robot(kind, x, y) {
        const ret = wasm.gpuview_spawn_robot(this.__wbg_ptr, kind, x, y);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * @param {number} x
     * @param {number} y
     * @returns {number | undefined}
     */
    spawn_runner(x, y) {
        const ret = wasm.gpuview_spawn_runner(this.__wbg_ptr, x, y);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
    /**
     * A particle of `material` thrown from world pixel (x, y) at (vx, vy) m/s, joining with the tick after next.
     * @param {number} material
     * @param {number} x
     * @param {number} y
     * @param {number} vx
     * @param {number} vy
     */
    spray(material, x, y, vx, vy) {
        wasm.gpuview_spray(this.__wbg_ptr, material, x, y, vx, vy);
    }
    /**
     * Start `i` of `jp_scene::twin::STARTS` after its first tick on the CPU, as the CPU pane starts it. On the
     * canvas the solver draws by the CPU renderer's rules on the GPU; without one it draws nothing and `picture`
     * gives the particles drawn by the CPU's renderer itself, a frame or two late, with the tick they show.
     * @param {HTMLCanvasElement | null | undefined} canvas
     * @param {number} i
     * @param {number} extra
     * @returns {Promise<GpuView>}
     */
    static start(canvas, i, extra) {
        const ret = wasm.gpuview_start(isLikeNone(canvas) ? 0 : addToExternrefTable0(canvas), i, extra);
        return ret;
    }
    /**
     * One tick as `frame` takes them, without the picture: the game's loop steps the engine a tick at a time, as
     * many as the time owed, then draws once (pixel-game-4#17).
     * @param {number} x
     * @param {number} y
     * @param {boolean} pour
     * @param {boolean} push
     * @param {number} width_px
     * @param {number} material
     * @param {number} aim_rad
     * @param {number} pressure_pa
     */
    step(x, y, pour, push, width_px, material, aim_rad, pressure_pa) {
        const ret = wasm.gpuview_step(this.__wbg_ptr, x, y, pour, push, width_px, material, aim_rad, pressure_pa);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    stop_hose() {
        wasm.gpuview_stop_hose(this.__wbg_ptr);
    }
    /**
     * Most substeps the solver takes in a tick; a tick at the cap is a blow-up, reported, not a throttle.
     * @returns {number}
     */
    substep_cap() {
        const ret = wasm.gpuview_substep_cap(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    substeps() {
        const ret = wasm.gpuview_substeps(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Drains queued visual FX events as flat 6-float records: [kind, x_px, y_px, radius_px, intensity, variant].
     * @returns {Float32Array}
     */
    take_explosive_fx() {
        const ret = wasm.gpuview_take_explosive_fx(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * For probes (pixel-game-4#140): the copy `request_print` asked for, once it has landed, as a line of numbers,
     * "tick count asleep moving fast mean p50 p99 max" -- the particles, how many are asleep, how many move faster
     * than 0.05 m/s and than 0.5 m/s, and the speeds' mean, median, 99th percentile and maximum in m/s. Empty before.
     * @returns {string}
     */
    take_motion() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_take_motion(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Whether a new picture has landed since the last call; `picture` and `picture_tick` then give it.
     * @returns {boolean}
     */
    take_picture() {
        const ret = wasm.gpuview_take_picture(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * The copy `request_pore` asked for once it has landed, as JSON `{"tick":t,"grains":[[x_px,y_px,S,liquid],...],
     * "water":[[x_px,y_px],...]}`, every grain of a row that holds pore liquid with its saturation and the material id of
     * the liquid it holds (0 dry, pixel-game-4#193), and every particle of the reference pore fluid, y up; empty before.
     * @returns {string}
     */
    take_pore() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_take_pore(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The copy `request_print` asked for once it has landed, as "tick count hash", empty before. The hash is a
     * wrapping sum of FNV-1a over each particle's x, y, vx, vy bits, material and seed, so the slots' order, which
     * the GPU's appends do not fix, does not count.
     * @returns {string}
     */
    take_print() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_take_print(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Six floats per impact as in GpuView::fly, plus code 7 for the held sprite flash.
     * @returns {Float32Array}
     */
    take_runner_events_v1() {
        const ret = wasm.gpuview_take_runner_events_v1(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Returns the encoded `JPS1` snapshot once the GPU readback has landed.
     * @returns {Uint8Array | undefined}
     */
    take_setup_snapshot() {
        const ret = wasm.gpuview_take_setup_snapshot(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * A main battle tank with the middle of its tracks at world pixel x, standing on the ground surface at pixel
     * row y (the top of the ground under it), facing +x for a positive `facing`. Returns its id, or -1 if it did
     * not fit.
     * @param {number} x
     * @param {number} y
     * @param {number} facing
     * @returns {number}
     */
    tank(x, y, facing) {
        const ret = wasm.gpuview_tank(this.__wbg_ptr, x, y, facing);
        return ret;
    }
    /**
     * `set_overlay(1)` with `on`, `set_overlay(0)` without.
     * @param {boolean} on
     */
    temperature_view(on) {
        wasm.gpuview_temperature_view(this.__wbg_ptr, on);
    }
    /**
     * A tick in which nothing moves: takes in what was placed while paused.
     */
    tick_held() {
        const ret = wasm.gpuview_tick_held(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * One game step's length, s: the engine's tick, from its rate in full precision. The f32 the engine steps with
     * is a part in ten million long, enough to put six ticks at 60 Hz under the rifle's 10 Hz band.
     * @returns {number}
     */
    tick_s() {
        const ret = wasm.gpuview_tick_s(this.__wbg_ptr);
        return ret;
    }
    /**
     * Ticks run, the start's first included, as `jp_tick` counts them on the CPU.
     * @returns {number}
     */
    ticks() {
        const ret = wasm.gpuview_ticks(this.__wbg_ptr);
        return ret;
    }
    /**
     * Host `id`'s bucket order, held until the next (pixel-game-4#301): the tilt's rate -1 to 1 (positive crowds
     * back) and an angle to tilt it to, degrees from its drawn pose (not a number: none, the rate moves it). The
     * throttle and the arm's order stand.
     * @param {number} id
     * @param {number} rate
     * @param {number} to_deg
     */
    tilt(id, rate, to_deg) {
        wasm.gpuview_tilt(this.__wbg_ptr, id, rate, to_deg);
    }
    /**
     * The heat tool's three fluxes (low, medium, high) as shares of the high one, which `warm`'s `sign` takes, then the
     * default's index, 0 to 2 (settings.toml `heat.tool_*_w_m2`).
     * @returns {Float32Array}
     */
    tool_levels() {
        const ret = wasm.gpuview_tool_levels(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * A placed gun on its stand at world pixel column x, facing +x for a positive `facing`, standing on the first
     * ground or grains at or below row y (or the top of the ground it is buried in). Returns its id, or -1 with
     * nothing under it or nothing to stand on.
     * @param {number} x
     * @param {number} y
     * @param {number} facing
     * @returns {number}
     */
    turret(x, y, facing) {
        const ret = wasm.gpuview_turret(this.__wbg_ptr, x, y, facing);
        return ret;
    }
    /**
     * Fires host `id`'s blob in `slot` (data/mounts.toml `row = "blob"`) at `power`, of `palette` if the row takes
     * the page's material: the clump queued for the next tick and the host's gun recoiling with its momentum.
     * Returns count, kg, momentum x, y N s, refused (the whole blob, if any of it was in ground, a body or off the
     * grid); empty with no such row or muzzle.
     * @param {number} id
     * @param {number} slot
     * @param {number} power
     * @param {number} palette
     * @returns {Float32Array}
     */
    vehicle_blob(id, slot, power, palette) {
        const ret = wasm.gpuview_vehicle_blob(this.__wbg_ptr, id, slot, power, palette);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Fires gun row `row` (data/guns.toml, at this world's scale) from host `id`'s muzzle along its bore at `power`
     * (pixel-game-4#266: a share of the muzzle speed, 0.1 to 1; not a number, 1): the game flies the shot as any
     * gun's, and the host's gun takes back the momentum it carried (jp-play mounts.rs). Returns the shot's Σ m s,
     * N s, or 0 with no muzzle or no such row.
     * @param {number} id
     * @param {number} row
     * @param {number} power
     * @returns {number}
     */
    vehicle_fire(id, row, power) {
        const ret = wasm.gpuview_vehicle_fire(this.__wbg_ptr, id, row, power);
        return ret;
    }
    /**
     * Holds host `id`'s stream in `slot` on at `power` (of `palette` if the row takes the page's material), or lets
     * it go: while held it runs every tick (`emit_held`). False with no such row.
     * @param {number} id
     * @param {number} slot
     * @param {boolean} on
     * @param {number} power
     * @param {number} palette
     * @returns {boolean}
     */
    vehicle_hold(id, slot, on, power, palette) {
        const ret = wasm.gpuview_vehicle_hold(this.__wbg_ptr, id, slot, on, power, palette);
        return ret !== 0;
    }
    /**
     * What host `id`'s stream in `slot` delivers at `power` (of `palette` if the row takes the page's material) and
     * its set width: width px, width m, speed m/s, mass flow kg/s, force N, one particle's kg, and the narrowest and
     * widest it may be set to, px. Empty with no such row or material.
     * @param {number} id
     * @param {number} slot
     * @param {number} power
     * @param {number} palette
     * @returns {Float32Array}
     */
    vehicle_stream_rate(id, slot, power, palette) {
        const ret = wasm.gpuview_vehicle_stream_rate(this.__wbg_ptr, id, slot, power, palette);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Sets host `id`'s stream in `slot` to `px` wide (0, the row's own), held within the row's range (data/mounts.toml
     * `width_px`, `width_max_px`). Returns the width it runs at; 0 with no such stream row.
     * @param {number} id
     * @param {number} slot
     * @param {number} px
     * @returns {number}
     */
    vehicle_stream_width(id, slot, px) {
        const ret = wasm.gpuview_vehicle_stream_width(this.__wbg_ptr, id, slot, px);
        return ret >>> 0;
    }
    /**
     * Host `id`'s stream books since they were last cleared: ticks held, particles put out, kg, particles refused,
     * the kg its setting owed, momentum x, y N s. Zeros for a host that has not streamed.
     * @param {number} id
     * @returns {Float64Array}
     */
    vehicle_streamed(id) {
        const ret = wasm.gpuview_vehicle_streamed(this.__wbg_ptr, id);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * Clears host `id`'s stream books.
     * @param {number} id
     */
    vehicle_streamed_reset(id) {
        wasm.gpuview_vehicle_streamed_reset(this.__wbg_ptr, id);
    }
    /**
     * The hosts in the world as JSON, for the control selector and the mounts: id, kind, the hull's centre in world
     * pixels, speed m/s, throttle, gun elevation in degrees, the load on rock and on loose ground, N; the facing, the
     * muzzle in world pixels and the bore's angle from +x in degrees, the elevation the aim point asks for and the
     * limits, degrees, the aim point in world pixels or null, and the hull's velocity, m/s; the middle of a tank's
     * footprint (ADR 0119) in world pixels, or null, and the world's pixel, m.
     * @returns {string}
     */
    vehicles() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_vehicles(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Live strained & cracked wall pixels for the viewer overlay: `[x_px, y_px, stress, cracked]` * N.
     * @returns {Float32Array}
     */
    vessel_stress() {
        const ret = wasm.gpuview_vessel_stress(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Changes when the cached wall overlay needs uploading to the viewer.
     * @returns {number}
     */
    vessel_stress_revision() {
        const ret = wasm.gpuview_vessel_stress_revision(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * True when loose particles and at least one sealed cavity can build pressure.
     * @returns {boolean}
     */
    vessels_busy() {
        const ret = wasm.gpuview_vessels_busy(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * JSON telemetry for vessel pressure, ruptures & detached rigid-body shards.
     * @returns {string}
     */
    vessels_info() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.gpuview_vessels_info(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {number}
     */
    vmax() {
        const ret = wasm.gpuview_vmax(this.__wbg_ptr);
        return ret;
    }
    /**
     * The heat tool over the next frame's ticks (ADR 0048): at (x, y) in canvas pixels from the top left,
     * `width_px` world pixels across, warming (a positive `sign`) or cooling (a negative) with that share of the high flux, 1 at most.
     * @param {number} x
     * @param {number} y
     * @param {number} width_px
     * @param {number} sign
     */
    warm(x, y, width_px, sign) {
        wasm.gpuview_warm(this.__wbg_ptr, x, y, width_px, sign);
    }
    /**
     * @param {number} kind
     * @param {number} x
     * @param {number} y
     * @param {number} drive
     * @param {number} strength
     * @returns {number | undefined}
     */
    workshop_place(kind, x, y, drive, strength) {
        const ret = wasm.gpuview_workshop_place(this.__wbg_ptr, kind, x, y, drive, strength);
        return ret === Number.MAX_SAFE_INTEGER ? undefined : ret;
    }
}
if (Symbol.dispose) GpuView.prototype[Symbol.dispose] = GpuView.prototype.free;

/**
 * One undo step on its way: the ground, bodies and blobs at the press, and the particles' own copy.
 */
export class HeldSetup {
    static __wrap(ptr) {
        const obj = Object.create(HeldSetup.prototype);
        obj.__wbg_ptr = ptr;
        HeldSetupFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        HeldSetupFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_heldsetup_free(ptr, 0);
    }
    /**
     * The copy was lost and will never land.
     * @returns {boolean}
     */
    failed() {
        const ret = wasm.heldsetup_failed(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * The encoded `JPS1` snapshot once the particles have landed, handed over once.
     * @param {GpuView} view
     * @returns {Uint8Array | undefined}
     */
    take(view) {
        _assertClass(view, GpuView);
        const ret = wasm.heldsetup_take(this.__wbg_ptr, view.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
}
if (Symbol.dispose) HeldSetup.prototype[Symbol.dispose] = HeldSetup.prototype.free;

/**
 * Sandboxes built from here on take the light version's steps, or with `on` false the settings file's.
 * @param {boolean} on
 */
export function use_light_steps(on) {
    wasm.use_light_steps(on);
}

/**
 * Builds views from here on over the built-in table with `rows` (the `data/materials.toml` row format) laid over
 * it; no rows go back to the built-in table. Refused with why, the table in use unchanged.
 * @param {string} rows
 */
export function use_materials(rows) {
    const ptr0 = passStringToWasm0(rows, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.use_materials(ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_30c8987f7c2ed4e2: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return ret;
        },
        __wbg_Window_a2a6c4d665047b14: function(arg0) {
            const ret = arg0.Window;
            return ret;
        },
        __wbg_WorkerGlobalScope_2664448a7c667d67: function(arg0) {
            const ret = arg0.WorkerGlobalScope;
            return ret;
        },
        __wbg___wbindgen_debug_string_4687d8d8c2017d52: function(arg0, arg1) {
            const ret = debugString(arg1);
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_is_function_1f9d30630b8b1d3d: function(arg0) {
            const ret = typeof(arg0) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_null_e343b7d08827ba72: function(arg0) {
            const ret = arg0 === null;
            return ret;
        },
        __wbg___wbindgen_is_string_90b56bc79aad6f6c: function(arg0) {
            const ret = typeof(arg0) === 'string';
            return ret;
        },
        __wbg___wbindgen_is_undefined_8865fb403f8fe9d8: function(arg0) {
            const ret = arg0 === undefined;
            return ret;
        },
        __wbg___wbindgen_string_get_0380ccaa2f57f0d9: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'string' ? obj : undefined;
            var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            var len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_throw_41e9ee4f547fc59a: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg__wbg_cb_unref_dcc1a90847f04c41: function(arg0) {
            arg0._wbg_cb_unref();
        },
        __wbg_beginComputePass_b9a325184985e6ff: function(arg0, arg1) {
            const ret = arg0.beginComputePass(arg1);
            return ret;
        },
        __wbg_beginRenderPass_3c53642423af50dc: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.beginRenderPass(arg1);
            return ret;
        }, arguments); },
        __wbg_call_187d372bd5fdd4aa: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_clearBuffer_3d5a3057c3c8a9bf: function(arg0, arg1, arg2, arg3) {
            arg0.clearBuffer(arg1, arg2, arg3);
        },
        __wbg_clearBuffer_82ba999c294f42fb: function(arg0, arg1, arg2) {
            arg0.clearBuffer(arg1, arg2);
        },
        __wbg_configure_1e2c1c9edad07d26: function() { return handleError(function (arg0, arg1) {
            arg0.configure(arg1);
        }, arguments); },
        __wbg_copyBufferToBuffer_01766818654a9868: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4);
        }, arguments); },
        __wbg_copyBufferToBuffer_9c174b96fb08d551: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
            arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4, arg5);
        }, arguments); },
        __wbg_createBindGroupLayout_b1bd63b4e88459d8: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createBindGroupLayout(arg1);
            return ret;
        }, arguments); },
        __wbg_createBindGroup_f539b26ca341308f: function(arg0, arg1) {
            const ret = arg0.createBindGroup(arg1);
            return ret;
        },
        __wbg_createBuffer_d800e9b1d41b2ee5: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createBuffer(arg1);
            return ret;
        }, arguments); },
        __wbg_createCommandEncoder_3352d1ffc36c6fc0: function(arg0, arg1) {
            const ret = arg0.createCommandEncoder(arg1);
            return ret;
        },
        __wbg_createComputePipeline_224fa2618d9948a0: function(arg0, arg1) {
            const ret = arg0.createComputePipeline(arg1);
            return ret;
        },
        __wbg_createPipelineLayout_6eab52c327118937: function(arg0, arg1) {
            const ret = arg0.createPipelineLayout(arg1);
            return ret;
        },
        __wbg_createRenderPipeline_0ebb7ebc653e9207: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createRenderPipeline(arg1);
            return ret;
        }, arguments); },
        __wbg_createShaderModule_cefa51336cb288ae: function(arg0, arg1) {
            const ret = arg0.createShaderModule(arg1);
            return ret;
        },
        __wbg_createView_da41c2d2cb212715: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createView(arg1);
            return ret;
        }, arguments); },
        __wbg_description_83b8a393160021b9: function(arg0, arg1) {
            const ret = arg1.description;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg_destroy_275564a0a8b8d071: function(arg0) {
            arg0.destroy();
        },
        __wbg_dispatchWorkgroupsIndirect_efe17f2da3a39a3f: function(arg0, arg1, arg2) {
            arg0.dispatchWorkgroupsIndirect(arg1, arg2);
        },
        __wbg_dispatchWorkgroups_56b943172790add0: function(arg0, arg1, arg2, arg3) {
            arg0.dispatchWorkgroups(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0);
        },
        __wbg_document_9854e03c05fc8834: function(arg0) {
            const ret = arg0.document;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_draw_086a9578fc9898c2: function(arg0, arg1, arg2, arg3, arg4) {
            arg0.draw(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
        },
        __wbg_end_82fd0c12ba185009: function(arg0) {
            arg0.end();
        },
        __wbg_end_b57473834b877409: function(arg0) {
            arg0.end();
        },
        __wbg_error_773b8acdc5d533ca: function(arg0, arg1) {
            console.error(getStringFromWasm0(arg0, arg1));
        },
        __wbg_error_8c8dff942c7c4f11: function(arg0) {
            const ret = arg0.error;
            return ret;
        },
        __wbg_features_dec7bd2fd3d91bd6: function(arg0) {
            const ret = arg0.features;
            return ret;
        },
        __wbg_finish_09ec094c10f41e7b: function(arg0) {
            const ret = arg0.finish();
            return ret;
        },
        __wbg_finish_ec1c191f66a895b1: function(arg0, arg1) {
            const ret = arg0.finish(arg1);
            return ret;
        },
        __wbg_getBindGroupLayout_fb40c3b93d37f466: function(arg0, arg1) {
            const ret = arg0.getBindGroupLayout(arg1 >>> 0);
            return ret;
        },
        __wbg_getContext_635e36719cad2623: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_getContext_e567868594d2e0c6: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_getCurrentTexture_9f3b84d0eaa6cd95: function() { return handleError(function (arg0) {
            const ret = arg0.getCurrentTexture();
            return ret;
        }, arguments); },
        __wbg_getMappedRange_fb54c6327b2d8d20: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getMappedRange(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_getPreferredCanvasFormat_0ef5034c8902201b: function(arg0) {
            const ret = arg0.getPreferredCanvasFormat();
            return (__wbindgen_enum_GpuTextureFormat.indexOf(ret) + 1 || 102) - 1;
        },
        __wbg_get_fd12a9100976c296: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_gpu_afdd4387c7afe5f9: function(arg0) {
            const ret = arg0.gpu;
            return ret;
        },
        __wbg_gpuview_new: function(arg0) {
            const ret = GpuView.__wrap(arg0);
            return ret;
        },
        __wbg_has_eafa12e457ea88fb: function(arg0, arg1, arg2) {
            const ret = arg0.has(getStringFromWasm0(arg1, arg2));
            return ret;
        },
        __wbg_height_fc97e1a0c2e7331f: function(arg0) {
            const ret = arg0.height;
            return ret;
        },
        __wbg_info_971d8b9db3dae69f: function(arg0) {
            const ret = arg0.info;
            return ret;
        },
        __wbg_instanceof_GpuOutOfMemoryError_5c3b8a2499f59adb: function(arg0) {
            let result;
            try {
                result = arg0 instanceof GPUOutOfMemoryError;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_GpuValidationError_7659e07b12d4e184: function(arg0) {
            let result;
            try {
                result = arg0 instanceof GPUValidationError;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Window_82d71df4eddf88bc: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Window;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_isFallbackAdapter_4c8cc3b18677460a: function(arg0) {
            const ret = arg0.isFallbackAdapter;
            return ret;
        },
        __wbg_label_7add8cb37a6ef98f: function(arg0, arg1) {
            const ret = arg1.label;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg_length_7f3c00c40364105e: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_limits_601ad2e086ef8141: function(arg0) {
            const ret = arg0.limits;
            return ret;
        },
        __wbg_lost_bb454eb62101af1a: function(arg0) {
            const ret = arg0.lost;
            return ret;
        },
        __wbg_mapAsync_b0597127f5037286: function(arg0, arg1, arg2, arg3) {
            const ret = arg0.mapAsync(arg1 >>> 0, arg2, arg3);
            return ret;
        },
        __wbg_maxBindGroupsPlusVertexBuffers_52369f089736ef9d: function(arg0) {
            const ret = arg0.maxBindGroupsPlusVertexBuffers;
            return ret;
        },
        __wbg_maxBindGroups_4e424afe6ce86ca2: function(arg0) {
            const ret = arg0.maxBindGroups;
            return ret;
        },
        __wbg_maxBindingsPerBindGroup_7d035da36821c44f: function(arg0) {
            const ret = arg0.maxBindingsPerBindGroup;
            return ret;
        },
        __wbg_maxBufferSize_423f4a084e32a195: function(arg0) {
            const ret = arg0.maxBufferSize;
            return ret;
        },
        __wbg_maxColorAttachmentBytesPerSample_c4cd9126f6d287c6: function(arg0) {
            const ret = arg0.maxColorAttachmentBytesPerSample;
            return ret;
        },
        __wbg_maxColorAttachments_d924670762b9e250: function(arg0) {
            const ret = arg0.maxColorAttachments;
            return ret;
        },
        __wbg_maxComputeInvocationsPerWorkgroup_707a3868f7cebb59: function(arg0) {
            const ret = arg0.maxComputeInvocationsPerWorkgroup;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeX_0a4d99463cbd6e5e: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeX;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeY_85123ea0587f7558: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeY;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeZ_a3186b4c5267d44f: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeZ;
            return ret;
        },
        __wbg_maxComputeWorkgroupStorageSize_57b297355cfb6204: function(arg0) {
            const ret = arg0.maxComputeWorkgroupStorageSize;
            return ret;
        },
        __wbg_maxComputeWorkgroupsPerDimension_4158f95e673d54c4: function(arg0) {
            const ret = arg0.maxComputeWorkgroupsPerDimension;
            return ret;
        },
        __wbg_maxDynamicStorageBuffersPerPipelineLayout_226b0b70910aa16c: function(arg0) {
            const ret = arg0.maxDynamicStorageBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxDynamicUniformBuffersPerPipelineLayout_0e835fda711fc7e6: function(arg0) {
            const ret = arg0.maxDynamicUniformBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxInterStageShaderVariables_8c4a1d727e2aa35a: function(arg0) {
            const ret = arg0.maxInterStageShaderVariables;
            return ret;
        },
        __wbg_maxSampledTexturesPerShaderStage_6675f5e91d9a728a: function(arg0) {
            const ret = arg0.maxSampledTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxSamplersPerShaderStage_1910fa38a6ed1e1f: function(arg0) {
            const ret = arg0.maxSamplersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageBufferBindingSize_2e244bded070b18d: function(arg0) {
            const ret = arg0.maxStorageBufferBindingSize;
            return ret;
        },
        __wbg_maxStorageBuffersPerShaderStage_a285f3ebca51ca0d: function(arg0) {
            const ret = arg0.maxStorageBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageTexturesPerShaderStage_7aa946f0fc322a2b: function(arg0) {
            const ret = arg0.maxStorageTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxTextureArrayLayers_0e699147ad00502d: function(arg0) {
            const ret = arg0.maxTextureArrayLayers;
            return ret;
        },
        __wbg_maxTextureDimension1D_aabf6add54decfe2: function(arg0) {
            const ret = arg0.maxTextureDimension1D;
            return ret;
        },
        __wbg_maxTextureDimension2D_dd598b27e9c0c1c4: function(arg0) {
            const ret = arg0.maxTextureDimension2D;
            return ret;
        },
        __wbg_maxTextureDimension3D_f944266c65dfd1a9: function(arg0) {
            const ret = arg0.maxTextureDimension3D;
            return ret;
        },
        __wbg_maxUniformBufferBindingSize_59fa6be7cfbeeb53: function(arg0) {
            const ret = arg0.maxUniformBufferBindingSize;
            return ret;
        },
        __wbg_maxUniformBuffersPerShaderStage_bee5f00a4d706c7f: function(arg0) {
            const ret = arg0.maxUniformBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxVertexAttributes_5cf6392c4e9033fe: function(arg0) {
            const ret = arg0.maxVertexAttributes;
            return ret;
        },
        __wbg_maxVertexBufferArrayStride_548baa887375d865: function(arg0) {
            const ret = arg0.maxVertexBufferArrayStride;
            return ret;
        },
        __wbg_maxVertexBuffers_75d881156591f5da: function(arg0) {
            const ret = arg0.maxVertexBuffers;
            return ret;
        },
        __wbg_message_2aad50368e15e8f1: function(arg0, arg1) {
            const ret = arg1.message;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg_message_ab4cad9eeb386607: function(arg0, arg1) {
            const ret = arg1.message;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg_minStorageBufferOffsetAlignment_5ba9b77792bdadb3: function(arg0) {
            const ret = arg0.minStorageBufferOffsetAlignment;
            return ret;
        },
        __wbg_minUniformBufferOffsetAlignment_ab7d52a5293b22bd: function(arg0) {
            const ret = arg0.minUniformBufferOffsetAlignment;
            return ret;
        },
        __wbg_navigator_2156486643462a87: function(arg0) {
            const ret = arg0.navigator;
            return ret;
        },
        __wbg_navigator_c9bce48d4b578c9c: function(arg0) {
            const ret = arg0.navigator;
            return ret;
        },
        __wbg_new_617a8cdb8bb1130e: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_a217df4351db4b9b: function() { return handleError(function (arg0, arg1) {
            const ret = new OffscreenCanvas(arg0 >>> 0, arg1 >>> 0);
            return ret;
        }, arguments); },
        __wbg_new_typed_689a3a281a8d4da6: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_typed_b01cb72a8af741a3: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined_______true_(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return ret;
            } finally {
                state0.a = 0;
            }
        },
        __wbg_new_with_byte_offset_and_length_2f5d7fc2a828b74d: function(arg0, arg1, arg2) {
            const ret = new Uint8Array(arg0, arg1 >>> 0, arg2 >>> 0);
            return ret;
        },
        __wbg_onSubmittedWorkDone_1190213cee1ecf7e: function(arg0) {
            const ret = arg0.onSubmittedWorkDone();
            return ret;
        },
        __wbg_prototypesetcall_bc27214492979395: function(arg0, arg1, arg2) {
            Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
        },
        __wbg_querySelectorAll_6aebfe3df1fb2014: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.querySelectorAll(getStringFromWasm0(arg1, arg2));
            return ret;
        }, arguments); },
        __wbg_queueMicrotask_9833f9a49df95a49: function(arg0) {
            const ret = arg0.queueMicrotask;
            return ret;
        },
        __wbg_queueMicrotask_a72f977e97f23c5f: function(arg0) {
            queueMicrotask(arg0);
        },
        __wbg_queue_7b62c28143d44293: function(arg0) {
            const ret = arg0.queue;
            return ret;
        },
        __wbg_reason_b4fa3af867fc4430: function(arg0) {
            const ret = arg0.reason;
            return (__wbindgen_enum_GpuDeviceLostReason.indexOf(ret) + 1 || 3) - 1;
        },
        __wbg_requestAdapter_a539af006419f2e9: function(arg0, arg1) {
            const ret = arg0.requestAdapter(arg1);
            return ret;
        },
        __wbg_requestDevice_5cb8a582e55d08cb: function(arg0, arg1) {
            const ret = arg0.requestDevice(arg1);
            return ret;
        },
        __wbg_resolve_0076e10020304ede: function(arg0) {
            const ret = Promise.resolve(arg0);
            return ret;
        },
        __wbg_setBindGroup_0b7c2a055ef1f314: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.setBindGroup(arg1 >>> 0, arg2, getArrayU32FromWasm0(arg3, arg4), arg5, arg6 >>> 0);
        }, arguments); },
        __wbg_setBindGroup_11bdbb60cc8b54b9: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.setBindGroup(arg1 >>> 0, arg2, getArrayU32FromWasm0(arg3, arg4), arg5, arg6 >>> 0);
        }, arguments); },
        __wbg_setBindGroup_418c3e0eb6943ce0: function(arg0, arg1, arg2) {
            arg0.setBindGroup(arg1 >>> 0, arg2);
        },
        __wbg_setBindGroup_c83391351ce68826: function(arg0, arg1, arg2) {
            arg0.setBindGroup(arg1 >>> 0, arg2);
        },
        __wbg_setPipeline_5146f7b8d2b4af5c: function(arg0, arg1) {
            arg0.setPipeline(arg1);
        },
        __wbg_setPipeline_b6f981027e02cd16: function(arg0, arg1) {
            arg0.setPipeline(arg1);
        },
        __wbg_set_145a351398b48c65: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.set(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_set_34d08fd992d43d61: function(arg0, arg1, arg2) {
            arg0.set(arg1, arg2 >>> 0);
        },
        __wbg_set_a_82818effc94f6256: function(arg0, arg1) {
            arg0.a = arg1;
        },
        __wbg_set_access_a099cfbbeec9b96f: function(arg0, arg1) {
            arg0.access = __wbindgen_enum_GpuStorageTextureAccess[arg1];
        },
        __wbg_set_alpha_106f21a936a85eba: function(arg0, arg1) {
            arg0.alpha = arg1;
        },
        __wbg_set_alpha_mode_5544568dbac50280: function(arg0, arg1) {
            arg0.alphaMode = __wbindgen_enum_GpuCanvasAlphaMode[arg1];
        },
        __wbg_set_alpha_to_coverage_enabled_3372ce329447b8f1: function(arg0, arg1) {
            arg0.alphaToCoverageEnabled = arg1 !== 0;
        },
        __wbg_set_array_layer_count_22afa0a979e4ad55: function(arg0, arg1) {
            arg0.arrayLayerCount = arg1 >>> 0;
        },
        __wbg_set_array_stride_f64_6816040e5e7598c3: function(arg0, arg1) {
            arg0.arrayStride = arg1;
        },
        __wbg_set_aspect_a48d046965270281: function(arg0, arg1) {
            arg0.aspect = __wbindgen_enum_GpuTextureAspect[arg1];
        },
        __wbg_set_attributes_9e38cb1dde387a5b: function(arg0, arg1, arg2) {
            arg0.attributes = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_b_a3297ee7e7cac3a8: function(arg0, arg1) {
            arg0.b = arg1;
        },
        __wbg_set_base_array_layer_2435ba92c80346ae: function(arg0, arg1) {
            arg0.baseArrayLayer = arg1 >>> 0;
        },
        __wbg_set_base_mip_level_8b6093e875e7c65d: function(arg0, arg1) {
            arg0.baseMipLevel = arg1 >>> 0;
        },
        __wbg_set_beginning_of_pass_write_index_e552c5e8b8bbf52f: function(arg0, arg1) {
            arg0.beginningOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_beginning_of_pass_write_index_fa9ae10d5d2804ce: function(arg0, arg1) {
            arg0.beginningOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_bind_group_layouts_458c44ba55100b82: function(arg0, arg1, arg2) {
            arg0.bindGroupLayouts = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_binding_81b3fac7f7acaf8d: function(arg0, arg1) {
            arg0.binding = arg1 >>> 0;
        },
        __wbg_set_binding_b6cee57f35ac5190: function(arg0, arg1) {
            arg0.binding = arg1 >>> 0;
        },
        __wbg_set_blend_1a801617945f7945: function(arg0, arg1) {
            arg0.blend = arg1;
        },
        __wbg_set_buffer_1548ae88a9188037: function(arg0, arg1) {
            arg0.buffer = arg1;
        },
        __wbg_set_buffer_8d0ac64ad20dfc84: function(arg0, arg1) {
            arg0.buffer = arg1;
        },
        __wbg_set_buffers_5d0e0c50791f710e: function(arg0, arg1, arg2) {
            arg0.buffers = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_clear_value_gpu_color_dict_a9f763e8372ac1de: function(arg0, arg1) {
            arg0.clearValue = arg1;
        },
        __wbg_set_code_5d5b0b9e2fd0dca7: function(arg0, arg1, arg2) {
            arg0.code = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_color_8ecace4011f47d2e: function(arg0, arg1) {
            arg0.color = arg1;
        },
        __wbg_set_color_attachments_622fe2d5997fda7a: function(arg0, arg1, arg2) {
            arg0.colorAttachments = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_compare_080c9e492ff36990: function(arg0, arg1) {
            arg0.compare = __wbindgen_enum_GpuCompareFunction[arg1];
        },
        __wbg_set_compute_bc754d9e37f6e4c9: function(arg0, arg1) {
            arg0.compute = arg1;
        },
        __wbg_set_count_8ff0c9474e39a849: function(arg0, arg1) {
            arg0.count = arg1 >>> 0;
        },
        __wbg_set_cull_mode_85d2b4ab0ce3a564: function(arg0, arg1) {
            arg0.cullMode = __wbindgen_enum_GpuCullMode[arg1];
        },
        __wbg_set_depth_bias_95abf479cae3f3cd: function(arg0, arg1) {
            arg0.depthBias = arg1;
        },
        __wbg_set_depth_bias_clamp_ba3d0b8348151350: function(arg0, arg1) {
            arg0.depthBiasClamp = arg1;
        },
        __wbg_set_depth_bias_slope_scale_6b2584d93f5b9cd2: function(arg0, arg1) {
            arg0.depthBiasSlopeScale = arg1;
        },
        __wbg_set_depth_clear_value_e30a4c754c6b3b26: function(arg0, arg1) {
            arg0.depthClearValue = arg1;
        },
        __wbg_set_depth_compare_a90de4e3714397ab: function(arg0, arg1) {
            arg0.depthCompare = __wbindgen_enum_GpuCompareFunction[arg1];
        },
        __wbg_set_depth_fail_op_b5c64541d1b6b482: function(arg0, arg1) {
            arg0.depthFailOp = __wbindgen_enum_GpuStencilOperation[arg1];
        },
        __wbg_set_depth_load_op_932888016d762d3e: function(arg0, arg1) {
            arg0.depthLoadOp = __wbindgen_enum_GpuLoadOp[arg1];
        },
        __wbg_set_depth_read_only_be790175a1c2db9a: function(arg0, arg1) {
            arg0.depthReadOnly = arg1 !== 0;
        },
        __wbg_set_depth_stencil_attachment_54a8922f5fbe08bf: function(arg0, arg1) {
            arg0.depthStencilAttachment = arg1;
        },
        __wbg_set_depth_stencil_b7cffc59ad4da529: function(arg0, arg1) {
            arg0.depthStencil = arg1;
        },
        __wbg_set_depth_store_op_9054814f164ab55d: function(arg0, arg1) {
            arg0.depthStoreOp = __wbindgen_enum_GpuStoreOp[arg1];
        },
        __wbg_set_depth_write_enabled_31a821ee1fb3b0b3: function(arg0, arg1) {
            arg0.depthWriteEnabled = arg1 !== 0;
        },
        __wbg_set_device_210484a77b675c9c: function(arg0, arg1) {
            arg0.device = arg1;
        },
        __wbg_set_dimension_56332450afa3e0c0: function(arg0, arg1) {
            arg0.dimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_dst_factor_865ba9aaf187890c: function(arg0, arg1) {
            arg0.dstFactor = __wbindgen_enum_GpuBlendFactor[arg1];
        },
        __wbg_set_end_of_pass_write_index_8f164f9e60d4ad16: function(arg0, arg1) {
            arg0.endOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_end_of_pass_write_index_b54a8e3802b9ae0d: function(arg0, arg1) {
            arg0.endOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_entries_6f866302103b81e9: function(arg0, arg1, arg2) {
            arg0.entries = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_entries_f26b77ab9548e906: function(arg0, arg1, arg2) {
            arg0.entries = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_entry_point_71cef95c137b5774: function(arg0, arg1, arg2) {
            arg0.entryPoint = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_entry_point_ac8db535971761fe: function(arg0, arg1, arg2) {
            arg0.entryPoint = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_entry_point_b70f98f5025a114d: function(arg0, arg1, arg2) {
            arg0.entryPoint = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_external_texture_7f966c604c4f8098: function(arg0, arg1) {
            arg0.externalTexture = arg1;
        },
        __wbg_set_fail_op_d59d0187e4111dfe: function(arg0, arg1) {
            arg0.failOp = __wbindgen_enum_GpuStencilOperation[arg1];
        },
        __wbg_set_format_23f7f32549751d43: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_format_5080a858117ad2c1: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuVertexFormat[arg1];
        },
        __wbg_set_format_66735b94bd868ba2: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_format_7f2bdbfb101b1ae1: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_format_92732ea75d3b79f5: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_format_f009e603f7d4c28e: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_fragment_d2b0ec97d7cf8d47: function(arg0, arg1) {
            arg0.fragment = arg1;
        },
        __wbg_set_front_face_d3f8a2e07e7b25dd: function(arg0, arg1) {
            arg0.frontFace = __wbindgen_enum_GpuFrontFace[arg1];
        },
        __wbg_set_g_b527ee8a9bed553d: function(arg0, arg1) {
            arg0.g = arg1;
        },
        __wbg_set_has_dynamic_offset_0c72ffa900c5a269: function(arg0, arg1) {
            arg0.hasDynamicOffset = arg1 !== 0;
        },
        __wbg_set_height_c9789c1c77eaedff: function(arg0, arg1) {
            arg0.height = arg1 >>> 0;
        },
        __wbg_set_height_fde391767df1ce27: function(arg0, arg1) {
            arg0.height = arg1 >>> 0;
        },
        __wbg_set_label_09e2da5f8522dbe8: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_17202740051e9722: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_17b4858e1eef23dd: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_2fefb39c0e0dbbe8: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_3f2ccaafef5ff7c9: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_612add98a4398f92: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_70a09ee68d6b1b26: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_92cd3811e96b487c: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_9c2a186152427ee0: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_c7987704d29f284b: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_cfe64bca8945ee30: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_e02179cf97e95763: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_ee172cd5f6a96961: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_layout_454e3a091b390cd4: function(arg0, arg1) {
            arg0.layout = arg1;
        },
        __wbg_set_layout_4b5d5b12fbb72a76: function(arg0, arg1) {
            arg0.layout = arg1;
        },
        __wbg_set_layout_75dc1ca3f2421cff: function(arg0, arg1) {
            arg0.layout = arg1;
        },
        __wbg_set_layout_gpu_auto_layout_mode_06a2b95af1043098: function(arg0, arg1) {
            arg0.layout = __wbindgen_enum_GpuAutoLayoutMode[arg1];
        },
        __wbg_set_layout_gpu_auto_layout_mode_ee432e515c357fa8: function(arg0, arg1) {
            arg0.layout = __wbindgen_enum_GpuAutoLayoutMode[arg1];
        },
        __wbg_set_load_op_c56b1269acc2d51f: function(arg0, arg1) {
            arg0.loadOp = __wbindgen_enum_GpuLoadOp[arg1];
        },
        __wbg_set_mapped_at_creation_3f320fef6761b02c: function(arg0, arg1) {
            arg0.mappedAtCreation = arg1 !== 0;
        },
        __wbg_set_mask_c1079e551ec360dc: function(arg0, arg1) {
            arg0.mask = arg1 >>> 0;
        },
        __wbg_set_min_binding_size_f64_897e3cd4496ddec9: function(arg0, arg1) {
            arg0.minBindingSize = arg1;
        },
        __wbg_set_mip_level_count_047936c630acee7b: function(arg0, arg1) {
            arg0.mipLevelCount = arg1 >>> 0;
        },
        __wbg_set_mode_7edfbc344ef9c650: function(arg0, arg1) {
            arg0.mode = __wbindgen_enum_GpuCanvasToneMappingMode[arg1];
        },
        __wbg_set_module_392eeaa269f203b0: function(arg0, arg1) {
            arg0.module = arg1;
        },
        __wbg_set_module_715d37652c4998ec: function(arg0, arg1) {
            arg0.module = arg1;
        },
        __wbg_set_module_c9946af218d23b53: function(arg0, arg1) {
            arg0.module = arg1;
        },
        __wbg_set_multisample_ff72a7a5456cbeb7: function(arg0, arg1) {
            arg0.multisample = arg1;
        },
        __wbg_set_multisampled_039f032dc4b67367: function(arg0, arg1) {
            arg0.multisampled = arg1 !== 0;
        },
        __wbg_set_offset_f64_127e8a0aa5c5485a: function(arg0, arg1) {
            arg0.offset = arg1;
        },
        __wbg_set_offset_f64_457756429ede426d: function(arg0, arg1) {
            arg0.offset = arg1;
        },
        __wbg_set_onuncapturederror_bb813f1102da2296: function(arg0, arg1) {
            arg0.onuncapturederror = arg1;
        },
        __wbg_set_operation_00a77386523b88f9: function(arg0, arg1) {
            arg0.operation = __wbindgen_enum_GpuBlendOperation[arg1];
        },
        __wbg_set_pass_op_3cf10feb3d76ab97: function(arg0, arg1) {
            arg0.passOp = __wbindgen_enum_GpuStencilOperation[arg1];
        },
        __wbg_set_power_preference_b42d00a8facfbade: function(arg0, arg1) {
            arg0.powerPreference = __wbindgen_enum_GpuPowerPreference[arg1];
        },
        __wbg_set_primitive_e796cf76f0ff89f3: function(arg0, arg1) {
            arg0.primitive = arg1;
        },
        __wbg_set_query_set_f030702f1b69199f: function(arg0, arg1) {
            arg0.querySet = arg1;
        },
        __wbg_set_query_set_f9a94586851fdba2: function(arg0, arg1) {
            arg0.querySet = arg1;
        },
        __wbg_set_r_6ece4d74af63364f: function(arg0, arg1) {
            arg0.r = arg1;
        },
        __wbg_set_required_features_bbab71414c45e621: function(arg0, arg1, arg2) {
            arg0.requiredFeatures = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_required_limits_837f62d865e7cfac: function(arg0, arg1) {
            arg0.requiredLimits = arg1;
        },
        __wbg_set_resolve_target_gpu_texture_view_e4c1e3bbb8c27d87: function(arg0, arg1) {
            arg0.resolveTarget = arg1;
        },
        __wbg_set_resource_8fd8658b30d86ecf: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_resource_gpu_buffer_binding_33099b25da65b610: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_resource_gpu_texture_view_4cffe7bc7c8e5cbe: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_sample_type_ebc5fcd029513bda: function(arg0, arg1) {
            arg0.sampleType = __wbindgen_enum_GpuTextureSampleType[arg1];
        },
        __wbg_set_sampler_89cb4a7efcfc6005: function(arg0, arg1) {
            arg0.sampler = arg1;
        },
        __wbg_set_shader_location_3fb9f6a012eba494: function(arg0, arg1) {
            arg0.shaderLocation = arg1 >>> 0;
        },
        __wbg_set_size_f64_2f591b0654540477: function(arg0, arg1) {
            arg0.size = arg1;
        },
        __wbg_set_size_f64_e844c985b8f95261: function(arg0, arg1) {
            arg0.size = arg1;
        },
        __wbg_set_src_factor_6f2c9ec8e4d3d979: function(arg0, arg1) {
            arg0.srcFactor = __wbindgen_enum_GpuBlendFactor[arg1];
        },
        __wbg_set_stencil_back_c54d0443b8b6a957: function(arg0, arg1) {
            arg0.stencilBack = arg1;
        },
        __wbg_set_stencil_clear_value_a321b0e045bfd8c2: function(arg0, arg1) {
            arg0.stencilClearValue = arg1 >>> 0;
        },
        __wbg_set_stencil_front_3ff3f8385852efff: function(arg0, arg1) {
            arg0.stencilFront = arg1;
        },
        __wbg_set_stencil_load_op_37d20deccb26a0f1: function(arg0, arg1) {
            arg0.stencilLoadOp = __wbindgen_enum_GpuLoadOp[arg1];
        },
        __wbg_set_stencil_read_mask_021ef4271b24352c: function(arg0, arg1) {
            arg0.stencilReadMask = arg1 >>> 0;
        },
        __wbg_set_stencil_read_only_75fe66a2356d6e92: function(arg0, arg1) {
            arg0.stencilReadOnly = arg1 !== 0;
        },
        __wbg_set_stencil_store_op_501f91638dd386e6: function(arg0, arg1) {
            arg0.stencilStoreOp = __wbindgen_enum_GpuStoreOp[arg1];
        },
        __wbg_set_stencil_write_mask_ec1c12237e094bdd: function(arg0, arg1) {
            arg0.stencilWriteMask = arg1 >>> 0;
        },
        __wbg_set_step_mode_3cbbdeba1e5dfd62: function(arg0, arg1) {
            arg0.stepMode = __wbindgen_enum_GpuVertexStepMode[arg1];
        },
        __wbg_set_storage_texture_786aea7c5773b6c1: function(arg0, arg1) {
            arg0.storageTexture = arg1;
        },
        __wbg_set_store_op_678f33376d741711: function(arg0, arg1) {
            arg0.storeOp = __wbindgen_enum_GpuStoreOp[arg1];
        },
        __wbg_set_strip_index_format_70313df755145d5e: function(arg0, arg1) {
            arg0.stripIndexFormat = __wbindgen_enum_GpuIndexFormat[arg1];
        },
        __wbg_set_targets_674b33931e512fb1: function(arg0, arg1, arg2) {
            arg0.targets = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_texture_a33be3fe02ac6264: function(arg0, arg1) {
            arg0.texture = arg1;
        },
        __wbg_set_timestamp_writes_5f240bbaad97fcaf: function(arg0, arg1) {
            arg0.timestampWrites = arg1;
        },
        __wbg_set_timestamp_writes_de6a09f299b71b76: function(arg0, arg1) {
            arg0.timestampWrites = arg1;
        },
        __wbg_set_tone_mapping_320c1aad31db2e7f: function(arg0, arg1) {
            arg0.toneMapping = arg1;
        },
        __wbg_set_topology_b92cfe523bd9653b: function(arg0, arg1) {
            arg0.topology = __wbindgen_enum_GpuPrimitiveTopology[arg1];
        },
        __wbg_set_type_43e0092f16775979: function(arg0, arg1) {
            arg0.type = __wbindgen_enum_GpuSamplerBindingType[arg1];
        },
        __wbg_set_type_79cec55caf4cdb6d: function(arg0, arg1) {
            arg0.type = __wbindgen_enum_GpuBufferBindingType[arg1];
        },
        __wbg_set_unclipped_depth_32b7caf29fa5633d: function(arg0, arg1) {
            arg0.unclippedDepth = arg1 !== 0;
        },
        __wbg_set_usage_1ee33d98267e787d: function(arg0, arg1) {
            arg0.usage = arg1 >>> 0;
        },
        __wbg_set_usage_2365e2704b1fdb10: function(arg0, arg1) {
            arg0.usage = arg1 >>> 0;
        },
        __wbg_set_usage_f3e34822998d2147: function(arg0, arg1) {
            arg0.usage = arg1 >>> 0;
        },
        __wbg_set_vertex_77ed7a1229239b5a: function(arg0, arg1) {
            arg0.vertex = arg1;
        },
        __wbg_set_view_dimension_893e2d16561e56e8: function(arg0, arg1) {
            arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_view_dimension_f2c5fe4bf927c3fe: function(arg0, arg1) {
            arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_view_formats_9c2f01a6f3b365c7: function(arg0, arg1, arg2) {
            arg0.viewFormats = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_view_gpu_texture_view_35f4655788535c4d: function(arg0, arg1) {
            arg0.view = arg1;
        },
        __wbg_set_view_gpu_texture_view_a532c825c52042c0: function(arg0, arg1) {
            arg0.view = arg1;
        },
        __wbg_set_visibility_d8a6821789538c25: function(arg0, arg1) {
            arg0.visibility = arg1 >>> 0;
        },
        __wbg_set_width_0ca908d167690992: function(arg0, arg1) {
            arg0.width = arg1 >>> 0;
        },
        __wbg_set_width_b0e1267db4b196b5: function(arg0, arg1) {
            arg0.width = arg1 >>> 0;
        },
        __wbg_set_write_mask_42d89f182ade6b2d: function(arg0, arg1) {
            arg0.writeMask = arg1 >>> 0;
        },
        __wbg_static_accessor_GLOBAL_266715b9d96ba635: function() {
            const ret = typeof global === 'undefined' ? null : global;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_GLOBAL_THIS_10fb7dc1ae063179: function() {
            const ret = typeof globalThis === 'undefined' ? null : globalThis;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_SELF_0b583911f537483a: function() {
            const ret = typeof self === 'undefined' ? null : self;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_WINDOW_d7f903d1508cbdc4: function() {
            const ret = typeof window === 'undefined' ? null : window;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_subgroupMaxSize_b43be0aa16182403: function(arg0) {
            const ret = arg0.subgroupMaxSize;
            return ret;
        },
        __wbg_subgroupMinSize_03feb6ee0cda6775: function(arg0) {
            const ret = arg0.subgroupMinSize;
            return ret;
        },
        __wbg_submit_077c85cc28e36892: function(arg0, arg1, arg2) {
            arg0.submit(getArrayJsValueViewFromWasm0(arg1, arg2));
        },
        __wbg_then_c8a35d4ad59c6b8e: function(arg0, arg1) {
            const ret = arg0.then(arg1);
            return ret;
        },
        __wbg_then_c949d5a25a4e78f8: function(arg0, arg1, arg2) {
            const ret = arg0.then(arg1, arg2);
            return ret;
        },
        __wbg_then_e71170d78fcf8954: function(arg0, arg1) {
            const ret = arg0.then(arg1);
            return ret;
        },
        __wbg_unconfigure_835307f58dc68d80: function(arg0) {
            arg0.unconfigure();
        },
        __wbg_unmap_6a96b14c9ef5f7f5: function(arg0) {
            arg0.unmap();
        },
        __wbg_valueOf_02fd4d101b7553c7: function(arg0) {
            const ret = arg0.valueOf();
            return ret;
        },
        __wbg_width_3d0dce3d9892e35e: function(arg0) {
            const ret = arg0.width;
            return ret;
        },
        __wbg_writeBuffer_f4bb3f54adfe1330: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.writeBuffer(arg1, arg2, getArrayU8FromWasm0(arg3, arg4), arg5, arg6);
        }, arguments); },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref], shim_idx: 1182, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___JsValue__core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("GPUDevice")], shim_idx: 1136, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("GPUDeviceLostInfo")], shim_idx: 1141, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_);
            return ret;
        },
        __wbindgen_generic_0000000000000004: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("GPUUncapturedErrorEvent")], shim_idx: 1141, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__208);
            return ret;
        },
        __wbindgen_generic_0000000000000005: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("any")], shim_idx: 1136, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__209);
            return ret;
        },
        __wbindgen_generic_0000000000000006: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("undefined")], shim_idx: 1136, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__210);
            return ret;
        },
        __wbindgen_generic_0000000000000007: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return ret;
        },
        __wbindgen_generic_0000000000000008: function(arg0, arg1) {
            // Cast intrinsic for `Ref(Slice(U8)) -> NamedExternref("Uint8Array")`.
            const ret = getArrayU8FromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_generic_0000000000000009: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            const offset = table.grow(4);
            table.set(0, undefined);
            table.set(offset + 0, undefined);
            table.set(offset + 1, null);
            table.set(offset + 2, true);
            table.set(offset + 3, false);
        },
    };
    return {
        __proto__: null,
        "./jp_webgpu_bg.js": import0,
    };
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_(arg0, arg1, arg2) {
    wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_(arg0, arg1, arg2);
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__208(arg0, arg1, arg2) {
    wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__208(arg0, arg1, arg2);
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___JsValue__core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___JsValue__core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_(arg0, arg1, arg2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true_(arg0, arg1, arg2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__209(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__209(arg0, arg1, arg2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__210(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___wasm_bindgen_3995b9356a83f3d6___sys__JsNullable_wgpu_38ce056371cc0aa4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_608f92abc48d28da___result__Result_____wasm_bindgen_3995b9356a83f3d6___JsError___true__210(arg0, arg1, arg2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined_______true_(arg0, arg1, arg2, arg3) {
    wasm.wasm_bindgen_3995b9356a83f3d6___convert__closures_____invoke___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined___js_sys_de10f5044c1e88cb___Function_fn_wasm_bindgen_3995b9356a83f3d6___JsValue_____wasm_bindgen_3995b9356a83f3d6___sys__Undefined_______true_(arg0, arg1, arg2, arg3);
}


const __wbindgen_enum_GpuAutoLayoutMode = ["auto"];


const __wbindgen_enum_GpuBlendFactor = ["zero", "one", "src", "one-minus-src", "src-alpha", "one-minus-src-alpha", "dst", "one-minus-dst", "dst-alpha", "one-minus-dst-alpha", "src-alpha-saturated", "constant", "one-minus-constant", "src1", "one-minus-src1", "src1-alpha", "one-minus-src1-alpha"];


const __wbindgen_enum_GpuBlendOperation = ["add", "subtract", "reverse-subtract", "min", "max"];


const __wbindgen_enum_GpuBufferBindingType = ["uniform", "storage", "read-only-storage"];


const __wbindgen_enum_GpuCanvasAlphaMode = ["opaque", "premultiplied"];


const __wbindgen_enum_GpuCanvasToneMappingMode = ["standard", "extended"];


const __wbindgen_enum_GpuCompareFunction = ["never", "less", "equal", "less-equal", "greater", "not-equal", "greater-equal", "always"];


const __wbindgen_enum_GpuCullMode = ["none", "front", "back"];


const __wbindgen_enum_GpuDeviceLostReason = ["unknown", "destroyed"];


const __wbindgen_enum_GpuFrontFace = ["ccw", "cw"];


const __wbindgen_enum_GpuIndexFormat = ["uint16", "uint32"];


const __wbindgen_enum_GpuLoadOp = ["load", "clear"];


const __wbindgen_enum_GpuPowerPreference = ["low-power", "high-performance"];


const __wbindgen_enum_GpuPrimitiveTopology = ["point-list", "line-list", "line-strip", "triangle-list", "triangle-strip"];


const __wbindgen_enum_GpuSamplerBindingType = ["filtering", "non-filtering", "comparison"];


const __wbindgen_enum_GpuStencilOperation = ["keep", "zero", "replace", "invert", "increment-clamp", "decrement-clamp", "increment-wrap", "decrement-wrap"];


const __wbindgen_enum_GpuStorageTextureAccess = ["write-only", "read-only", "read-write"];


const __wbindgen_enum_GpuStoreOp = ["store", "discard"];


const __wbindgen_enum_GpuTextureAspect = ["all", "stencil-only", "depth-only"];


const __wbindgen_enum_GpuTextureFormat = ["r8unorm", "r8snorm", "r8uint", "r8sint", "r16unorm", "r16snorm", "r16uint", "r16sint", "r16float", "rg8unorm", "rg8snorm", "rg8uint", "rg8sint", "r32uint", "r32sint", "r32float", "rg16unorm", "rg16snorm", "rg16uint", "rg16sint", "rg16float", "rgba8unorm", "rgba8unorm-srgb", "rgba8snorm", "rgba8uint", "rgba8sint", "bgra8unorm", "bgra8unorm-srgb", "rgb9e5ufloat", "rgb10a2uint", "rgb10a2unorm", "rg11b10ufloat", "rg32uint", "rg32sint", "rg32float", "rgba16unorm", "rgba16snorm", "rgba16uint", "rgba16sint", "rgba16float", "rgba32uint", "rgba32sint", "rgba32float", "stencil8", "depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float", "depth32float-stencil8", "bc1-rgba-unorm", "bc1-rgba-unorm-srgb", "bc2-rgba-unorm", "bc2-rgba-unorm-srgb", "bc3-rgba-unorm", "bc3-rgba-unorm-srgb", "bc4-r-unorm", "bc4-r-snorm", "bc5-rg-unorm", "bc5-rg-snorm", "bc6h-rgb-ufloat", "bc6h-rgb-float", "bc7-rgba-unorm", "bc7-rgba-unorm-srgb", "etc2-rgb8unorm", "etc2-rgb8unorm-srgb", "etc2-rgb8a1unorm", "etc2-rgb8a1unorm-srgb", "etc2-rgba8unorm", "etc2-rgba8unorm-srgb", "eac-r11unorm", "eac-r11snorm", "eac-rg11unorm", "eac-rg11snorm", "astc-4x4-unorm", "astc-4x4-unorm-srgb", "astc-5x4-unorm", "astc-5x4-unorm-srgb", "astc-5x5-unorm", "astc-5x5-unorm-srgb", "astc-6x5-unorm", "astc-6x5-unorm-srgb", "astc-6x6-unorm", "astc-6x6-unorm-srgb", "astc-8x5-unorm", "astc-8x5-unorm-srgb", "astc-8x6-unorm", "astc-8x6-unorm-srgb", "astc-8x8-unorm", "astc-8x8-unorm-srgb", "astc-10x5-unorm", "astc-10x5-unorm-srgb", "astc-10x6-unorm", "astc-10x6-unorm-srgb", "astc-10x8-unorm", "astc-10x8-unorm-srgb", "astc-10x10-unorm", "astc-10x10-unorm-srgb", "astc-12x10-unorm", "astc-12x10-unorm-srgb", "astc-12x12-unorm", "astc-12x12-unorm-srgb"];


const __wbindgen_enum_GpuTextureSampleType = ["float", "unfilterable-float", "depth", "sint", "uint"];


const __wbindgen_enum_GpuTextureViewDimension = ["1d", "2d", "2d-array", "cube", "cube-array", "3d"];


const __wbindgen_enum_GpuVertexFormat = ["uint8", "uint8x2", "uint8x4", "sint8", "sint8x2", "sint8x4", "unorm8", "unorm8x2", "unorm8x4", "snorm8", "snorm8x2", "snorm8x4", "uint16", "uint16x2", "uint16x4", "sint16", "sint16x2", "sint16x4", "unorm16", "unorm16x2", "unorm16x4", "snorm16", "snorm16x2", "snorm16x4", "float16", "float16x2", "float16x4", "float32", "float32x2", "float32x3", "float32x4", "uint32", "uint32x2", "uint32x3", "uint32x4", "sint32", "sint32x2", "sint32x3", "sint32x4", "unorm10-10-10-2", "unorm8x4-bgra"];


const __wbindgen_enum_GpuVertexStepMode = ["vertex", "instance"];
const GpuViewFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_gpuview_free(ptr, 1));
const HeldSetupFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_heldsetup_free(ptr, 1));

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => wasm.__wbindgen_destroy_closure(state.a, state.b));

function debugString(val) {
    // primitive types
    const type = typeof val;
    if (type == 'number' || type == 'boolean' || val == null) {
        return  `${val}`;
    }
    if (type == 'string') {
        return `"${val}"`;
    }
    if (type == 'symbol') {
        const description = val.description;
        if (description == null) {
            return 'Symbol';
        } else {
            return `Symbol(${description})`;
        }
    }
    if (type == 'function') {
        const name = val.name;
        if (typeof name == 'string' && name.length > 0) {
            return `Function(${name})`;
        } else {
            return 'Function';
        }
    }
    // objects
    if (Array.isArray(val)) {
        const length = val.length;
        let debug = '[';
        if (length > 0) {
            debug += debugString(val[0]);
        }
        for(let i = 1; i < length; i++) {
            debug += ', ' + debugString(val[i]);
        }
        debug += ']';
        return debug;
    }
    // Test for built-in
    const builtInMatches = /\[object ([^\]]+)\]/.exec(toString.call(val));
    let className;
    if (builtInMatches && builtInMatches.length > 1) {
        className = builtInMatches[1];
    } else {
        // Failed to match the standard '[object ClassName]'
        return toString.call(val);
    }
    if (className == 'Object') {
        // we're a user defined class or Object
        // JSON.stringify avoids problems with cycles, and is generally much
        // easier than looping through ownProperties of `val`.
        try {
            return 'Object(' + JSON.stringify(val) + ')';
        } catch (_) {
            return 'Object';
        }
    }
    // errors
    if (val instanceof Error) {
        return `${val.name}: ${val.message}\n${val.stack}`;
    }
    // TODO we could test for more things here, like `Set`s and `Map`s.
    return className;
}

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

function getArrayJsValueViewFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    const mem = getDataViewMemory0();
    const result = [];
    for (let i = ptr; i < ptr + 4 * len; i += 4) {
        result.push(wasm.__wbindgen_externrefs.get(mem.getUint32(i, true)));
    }
    return result;
}

function getArrayU16FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint16ArrayMemory0().subarray(ptr / 2, ptr / 2 + len);
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedDataViewMemory0 = null;
function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

let cachedFloat32ArrayMemory0 = null;
function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

let cachedFloat64ArrayMemory0 = null;
function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    return decodeText(ptr >>> 0, len);
}

let cachedUint16ArrayMemory0 = null;
function getUint16ArrayMemory0() {
    if (cachedUint16ArrayMemory0 === null || cachedUint16ArrayMemory0.byteLength === 0) {
        cachedUint16ArrayMemory0 = new Uint16Array(wasm.memory.buffer);
    }
    return cachedUint16ArrayMemory0;
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function makeMutClosure(arg0, arg1, f) {
    const state = { a: arg0, b: arg1, cnt: 1 };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        const a = state.a;
        state.a = 0;
        try {
            return f(a, state.b, ...args);
        } finally {
            state.a = a;
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            wasm.__wbindgen_destroy_closure(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passArrayF32ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 4, 4) >>> 0;
    getFloat32ArrayMemory0().set(arg, ptr / 4);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(ptr, len) {
    numBytesDecoded += len;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
        cachedTextDecoder.decode();
        numBytesDecoded = len;
    }
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedFloat32ArrayMemory0 = null;
    cachedFloat64ArrayMemory0 = null;
    cachedUint16ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('jp_webgpu_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
