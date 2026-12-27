<script>
  // Motif des faces de l'objet choisi (S06.9) : taille, rotation et décalage par face texturée,
  // lus par `material.pick` et réglés par `material.texture.set` (INV-1). En mode simple, la
  // taille seule. Rien ne s'affiche pour un objet sans face texturée.
  let { call, t, objectId, mode = "advanced", stamp = null } = $props();

  let faces = $state([]);
  let error = $state(null);

  async function reload(id) {
    let next = [];
    try {
      next = (await call("material.pick", { object_id: id }))?.textures ?? [];
    } catch {
      // Objet sans matière (cote, repère…) : pas de réglage.
    }
    // Une réponse en retard ne remplace pas celle de l'objet choisi depuis.
    if (id === objectId) faces = next;
  }

  $effect(() => {
    void stamp;
    reload(objectId);
  });

  async function set(face, change) {
    error = null;
    try {
      await call("material.texture.set", { object_id: objectId, face, ...change });
    } catch (e) {
      error = e?.message ?? String(e);
    }
    await reload(objectId);
  }

  const number = (raw) => (String(raw).trim() === "" ? NaN : Number(String(raw).replace(",", ".")));
  function scale(f, raw) {
    const n = number(raw);
    set(f.face, { scale_mm: Number.isNaN(n) ? null : n });
  }
  function rotation(f, raw) {
    const n = number(raw);
    set(f.face, { rotation_deg: Number.isNaN(n) ? 0 : n });
  }
  function offset(f, axis, raw) {
    const n = number(raw);
    const at = [...f.offset_mm];
    at[axis] = Number.isNaN(n) ? 0 : n;
    set(f.face, { offset_mm: at });
  }
</script>

{#if faces.length}
  <section data-face-textures aria-label={t("material-texture-title")}>
    <h3>{t("material-texture-title")}</h3>
    {#each faces as f (f.face)}
      <fieldset data-texture-face={f.face}>
        <legend>{t(`material-texture-face-${f.face}`)}</legend>
        <label>
          <span>{t("material-texture-scale")}</span>
          <input type="number" min="1" step="any" data-texture-scale value={f.scale_mm ?? f.side_mm} onchange={(e) => scale(f, e.currentTarget.value)} />
        </label>
        {#if mode !== "simple"}
          <label>
            <span>{t("material-texture-rotation")}</span>
            <input type="number" step="any" data-texture-rotation value={f.rotation_deg} onchange={(e) => rotation(f, e.currentTarget.value)} />
          </label>
          {#each ["x", "y"] as axis, i (axis)}
            <label>
              <span>{t(`material-texture-offset-${axis}`)}</span>
              <input type="number" step="any" data-texture-offset={axis} value={f.offset_mm[i]} onchange={(e) => offset(f, i, e.currentTarget.value)} />
            </label>
          {/each}
        {/if}
        <button type="button" data-texture-reset onclick={() => set(f.face, { reset: true })}>{t("material-texture-reset")}</button>
      </fieldset>
    {/each}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  section { padding: 4px 10px 10px; display: grid; gap: 6px; }
  h3 { margin: 0; font-size: inherit; }
  fieldset { display: grid; gap: 6px; margin: 0; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--radius-medium); min-width: 0; }
  legend, span { color: var(--muted); }
  label { display: grid; grid-template-columns: 1fr 1.2fr; align-items: center; gap: 8px; }
  input { min-width: 0; }
  button { justify-self: end; }
  .error { margin: 0; color: var(--warn); }
</style>
