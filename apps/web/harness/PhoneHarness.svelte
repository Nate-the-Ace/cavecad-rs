<script lang="ts">
  // The harness's phone page (`?phone`): the real phone shell (components/PhoneShell.svelte) on Pitfall Cave, opened
  // straight in the engine, so the phone screens (cave mode, Get ready) can be tapped through at phone size without
  // the app's sign-in and consent screens. Open http://localhost:5199/?phone with the browser at a phone's size.
  import { onMount } from 'svelte';
  import PhoneShell from '../src/components/PhoneShell.svelte';
  import { cave, changed } from '../src/lib/cave.svelte';
  import { engine, loadEngine } from '../src/lib/engine';
  import { DEMOS } from '../src/lib/demos';

  let ready = $state(false);
  onMount(async () => {
    await loadEngine();
    const demo = DEMOS.find((d) => d.id === 'pitfall') ?? DEMOS[0];
    engine.openDemo(demo.json);
    cave.name = 'Pitfall Cave';
    cave.hasCave = true;
    cave.trip = engine.notebookTrips().at(-1)?.id ?? '';
    cave.opened += 1;
    changed();
    ready = true;
  });
</script>

{#if ready}<div class="host"><PhoneShell /></div>{/if}

<style>
  .host { position: fixed; inset: 0; display: flex; }
</style>
