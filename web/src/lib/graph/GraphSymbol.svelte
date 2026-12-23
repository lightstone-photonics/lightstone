<script>
  /**
   * Schematic symbol of a component kind (style of the system view), 44 × 28 units.
   * `fiberType` colours a multimode fiber like its cable jacket (OM3 aqua, OM4 violet,
   * OM5 lime green); without it (palette, custom fiber) the optical orange is used.
   */
  let { kind, fiberType = null } = $props();
  const JACKET = { om3: '#3fd0d4', om4: '#b07cd8', om5: '#9bd94a' };
  const coil = $derived(JACKET[fiberType] ?? null);
</script>

<svg viewBox="0 0 44 28" class="sym" aria-hidden="true">
  {#if kind === 'prbs13q'}
    <rect x="3" y="5" width="38" height="18" rx="2" class="b" />
    <path d="M7,18 h5 v-4 h5 v8 h5 v-12 h5 v6 h5 v-3 h5" class="l" />
  {:else if kind === 'driver'}
    <path d="M10,4 L34,14 L10,24 Z" class="b" />
    <line x1="2" y1="14" x2="10" y2="14" class="l" /><line x1="34" y1="14" x2="42" y2="14" class="l" />
  {:else if kind === 'vcsel'}
    <rect x="3" y="3" width="26" height="22" rx="2" class="b" />
    <path d="M9,9 h14 l-7,10 z M9,19 h14" class="l" />
    <path d="M28,10 l10,-6 M28,16 l10,-6" class="o" /><path d="M36,3 l3,0.5 l-1.5,2.5 M36,9 l3,0.5 l-1.5,2.5" class="o" />
  {:else if kind === 'eml'}
    <rect x="3" y="3" width="13" height="22" rx="2" class="b" /><rect x="17" y="3" width="13" height="22" rx="2" class="b" />
    <path d="M6,14 h7 M9.5,10 v8" class="l thin" /><path d="M20,19 l3,-10 l3,10" class="l thin" />
    <path d="M30,14 h12" class="o" /><path d="M38,11 l4,3 l-4,3" class="o" />
  {:else if kind === 'polarizer'}
    <line x1="1" y1="14" x2="43" y2="14" class="o" /><rect x="18" y="2" width="8" height="24" rx="1" class="b" />
    {#each [6, 10, 14, 18, 22] as y}<line x1="19" y1={y} x2="25" y2={y} class="l thin" />{/each}
  {:else if kind === 'waveplate'}
    <line x1="1" y1="14" x2="43" y2="14" class="o" /><rect x="19" y="3" width="6" height="22" rx="1" class="b" />
    <path d="M30,6 a8,8 0 1 1 -2,16" class="l thin" />
  {:else if kind === 'polarization_controller'}
    <!-- Three paddles with fiber loops on a base (fiber paddle controller). -->
    <line x1="1" y1="20" x2="43" y2="20" class="o" /><line x1="4" y1="25" x2="40" y2="25" class="l thin" />
    {#each [11, 22, 33] as x, i}
      <ellipse cx={x} cy="11" rx={i === 1 ? 4.5 : 3.5} ry="8" class="b" /><circle cx={x} cy="11" r={i === 1 ? 2.6 : 2} class="o thin" />
      <line x1={x} y1="19" x2={x} y2="25" class="l thin" />
    {/each}
  {:else if kind === 'pbs' || kind === 'pbc'}
    <rect x="12" y="4" width="20" height="20" class="b" /><line x1="12" y1="24" x2="32" y2="4" class="l" />
    {#if kind === 'pbs'}<line x1="1" y1="14" x2="12" y2="14" class="o" /><line x1="32" y1="9" x2="43" y2="9" class="o" /><line x1="32" y1="19" x2="43" y2="19" class="o" />
    {:else}<line x1="1" y1="9" x2="12" y2="9" class="o" /><line x1="1" y1="19" x2="12" y2="19" class="o" /><line x1="32" y1="14" x2="43" y2="14" class="o" />{/if}
  {:else if kind === 'poincare_analyzer'}
    <circle cx="22" cy="14" r="11" class="b" /><ellipse cx="22" cy="14" rx="11" ry="4" class="l thin" /><line x1="22" y1="3" x2="22" y2="25" class="l thin" />
    <circle cx="28" cy="9" r="2" style="fill: #6cb6ff" />
  {:else if kind === 'connector'}
    <line x1="1" y1="14" x2="12" y2="14" class="o" /><line x1="32" y1="14" x2="43" y2="14" class="o" />
    <rect x="12" y="7" width="9" height="14" class="b" /><rect x="23" y="7" width="9" height="14" class="b" />
  {:else if kind === 'fmf'}
    {#each [8, 15, 22, 29, 36] as x}<ellipse cx={x} cy="14" rx="5" ry="10" class="coil" style="stroke: #5ce1ff" />{/each}
  {:else if kind === 'mode_mux' || kind === 'mode_demux'}
    <!-- Photonic lantern: several single-mode cores taper into one few-mode core. -->
    {#if kind === 'mode_mux'}
      <path d="M2,6 H12 L30,12 M2,14 H30 M2,22 H12 L30,16" class="o thin" /><line x1="30" y1="14" x2="43" y2="14" class="o" />
      <path d="M10,3 L32,10 V18 L10,25 Z" class="b" />
    {:else}
      <path d="M42,6 H32 L14,12 M42,14 H14 M42,22 H32 L14,16" class="o thin" /><line x1="1" y1="14" x2="14" y2="14" class="o" />
      <path d="M34,3 L12,10 V18 L34,25 Z" class="b" />
    {/if}
  {:else if kind === 'edfa'}
    <!-- Amplifier triangle with a coil of doped fiber. -->
    <line x1="1" y1="14" x2="9" y2="14" class="o" /><line x1="35" y1="14" x2="43" y2="14" class="o" />
    <path d="M9,3 L35,14 L9,25 Z" class="b" />
    <text x="13" y="17.5" class="t" style="font-size: 8px; fill: #f2d24b">Er</text>
  {:else if kind === 'erbium_fiber'}
    {#each [8, 15, 22, 29, 36] as x}<ellipse cx={x} cy="14" rx="5" ry="10" class="coil" style="stroke: #e86bd1" />{/each}
    <text x="17" y="17.5" class="t" style="font-size: 8px; fill: #e86bd1">Er</text>
  {:else if kind === 'pump_laser'}
    <rect x="3" y="5" width="22" height="18" rx="2" class="b" /><path d="M8,14 h12 M14,9 v10" class="l thin" />
    <path d="M25,14 h17" class="o" style="stroke: #ff6b6b" /><path d="M38,11 l4,3 l-4,3" class="o" style="stroke: #ff6b6b" />
  {:else if kind === 'qam_source'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    {#each [[14, 9], [30, 9], [14, 19], [30, 19]] as [x, y]}<circle cx={x} cy={y} r="2" style="fill: #5ce1ff" />{/each}
  {:else if kind === 'coherent_transmitter'}
    <rect x="3" y="3" width="26" height="22" rx="2" class="b" />
    <text x="8" y="17.5" class="t" style="font-size: 8px">I/Q</text>
    <path d="M29,14 h13" class="o" /><path d="M38,11 l4,3 l-4,3" class="o" />
  {:else if kind === 'coherent_receiver'}
    <line x1="1" y1="14" x2="12" y2="14" class="o" />
    <rect x="12" y="3" width="29" height="22" rx="2" class="b" />
    <line x1="26.5" y1="6" x2="26.5" y2="22" class="l thin" /><line x1="16" y1="14" x2="37" y2="14" class="l thin" />
    {#each [[22, 10], [31, 10], [22, 18], [31, 18]] as [x, y]}<circle cx={x} cy={y} r="1.6" style="fill: #ffd84d" />{/each}
  {:else if kind === 'laser'}
    <!-- Narrow-linewidth laser: a cavity with a single sharp line. -->
    <rect x="3" y="5" width="22" height="18" rx="2" class="b" /><path d="M14,8 v12" class="o" style="stroke: #5ce1ff" />
    <path d="M25,14 h17" class="o" /><path d="M38,11 l4,3 l-4,3" class="o" />
  {:else if kind === 'iq_dac'}
    <rect x="3" y="3" width="24" height="22" rx="2" class="b" />
    <path d="M7,19 h3 v-4 h3 v-4 h3 v4 h3 v-6 h3" class="l thin" />
    <path d="M27,9 h15 M27,19 h15" class="e" />
  {:else if kind === 'iq_modulator'}
    <!-- Nested Mach–Zehnder: two arms, each an MZM. -->
    <line x1="1" y1="14" x2="7" y2="14" class="o" /><line x1="37" y1="14" x2="43" y2="14" class="o" />
    <path d="M7,14 C11,14 11,7 15,7 H29 C33,7 33,14 37,14 M7,14 C11,14 11,21 15,21 H29 C33,21 33,14 37,14" class="o thin" />
    <rect x="17" y="4.5" width="10" height="5" rx="1" class="b" /><rect x="17" y="18.5" width="10" height="5" rx="1" class="b" />
  {:else if kind === 'coherent_frontend'}
    <!-- 90° hybrid with two balanced photodiode pairs. -->
    <line x1="1" y1="9" x2="8" y2="9" class="o" /><line x1="1" y1="19" x2="8" y2="19" class="o" />
    <rect x="8" y="3" width="20" height="22" rx="2" class="b" />
    <text x="10.5" y="16.5" class="t" style="font-size: 7px">90°</text>
    <path d="M28,9 h14 M28,19 h14" class="e" />
  {:else if kind === 'coherent_dsp'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    <line x1="22" y1="6" x2="22" y2="22" class="l thin" /><line x1="8" y1="14" x2="36" y2="14" class="l thin" />
    {#each [[16, 10], [28, 10], [16, 18], [28, 18]] as [x, y]}<circle cx={x} cy={y} r="1.6" style="fill: #ffd84d" />{/each}
  {:else if kind === 'camera'}
    <!-- Camera body with a lens; the sensor shows a spot. -->
    <line x1="1" y1="14" x2="7" y2="14" class="o" />
    <rect x="7" y="9" width="7" height="10" rx="1" class="b" />
    <rect x="14" y="4" width="27" height="20" rx="2" class="b" />
    <circle cx="27.5" cy="14" r="5" style="fill: #f6a03a; opacity: 0.85" />
  {:else if kind === 'fiber_launch'}
    <!-- Beam into a lens, focused onto a fiber in a 3-axis stage. -->
    <path d="M1,9 L13,9 M1,19 L13,19" class="o thin" />
    <ellipse cx="15" cy="14" rx="2.5" ry="9" class="b" />
    <path d="M17,6 L29,13.5 M17,22 L29,14.5" class="o thin" />
    <rect x="27" y="9" width="12" height="10" rx="1.5" class="b" />
    <line x1="30" y1="14" x2="43" y2="14" class="o" />
  {:else if kind === 'smf'}
    {#each [8, 15, 22, 29, 36] as x}<ellipse cx={x} cy="14" rx="5" ry="10" class="coil" style="stroke: #f2d24b" />{/each}
  {:else if kind === 'mmf' || kind === 'custom_fiber'}
    {#each [8, 15, 22, 29, 36] as x}<ellipse cx={x} cy="14" rx="5" ry="10" class="coil" style={coil ? `stroke: ${coil}` : ''} />{/each}
  {:else if kind === 'attenuator'}
    <rect x="6" y="4" width="32" height="20" rx="2" class="b" />
    <path d="M12,20 L32,8" class="l" /><path d="M28,7.5 l4,0.5 l-1.5,3.5" class="l" />
  {:else if kind === 'optical_isolator'}
    <!-- Diode symbol in a box: light passes one way only. -->
    <line x1="1" y1="14" x2="10" y2="14" class="o" /><line x1="34" y1="14" x2="43" y2="14" class="o" />
    <rect x="10" y="4" width="24" height="20" rx="2" class="b" />
    <path d="M16,8 v12 l10,-6 z" class="l" /><line x1="28" y1="8" x2="28" y2="20" class="l" />
  {:else if kind === 'bias_controller'}
    <!-- Three bias outputs with a dither/lock loop symbol. -->
    <rect x="3" y="3" width="26" height="22" rx="2" class="b" />
    <path d="M7,15 q3,-8 6,0 t6,0 t6,0" class="l thin" />
    <path d="M29,7 h13 M29,14 h13 M29,21 h13" class="e" />
  {:else if kind === 'splitter'}
    <path d="M2,14 H16 C24,14 26,6 42,6 M16,14 C24,14 26,22 42,22" class="o" />
    <rect x="12" y="9" width="12" height="10" rx="2" class="b" />
  {:else if kind === 'combiner'}
    <path d="M42,14 H28 C20,14 18,6 2,6 M28,14 C20,14 18,22 2,22" class="o" />
    <rect x="20" y="9" width="12" height="10" rx="2" class="b" />
  {:else if kind === 'bandpass_filter'}
    <line x1="1" y1="14" x2="6" y2="14" class="o" /><line x1="38" y1="14" x2="43" y2="14" class="o" />
    <rect x="6" y="3" width="32" height="22" rx="2" class="b" />
    <path d="M9,21 H15 C17,21 17,7 20,7 H24 C27,7 27,21 29,21 H35" class="o thin" />
  {:else if kind === 'wdm_mux'}
    {#each [['#c9a0ff', 5], ['#6cb6ff', 10.7], ['#9bd94a', 16.3], ['#f08a5d', 22]] as [c, y]}<line x1="1" y1={y} x2="10" y2={y} style="stroke: {c}" class="w" />{/each}
    <path d="M10,2 L32,9 V19 L10,26 Z" class="b" /><line x1="32" y1="14" x2="43" y2="14" class="o" />
  {:else if kind === 'wdm_demux'}
    {#each [['#c9a0ff', 5], ['#6cb6ff', 10.7], ['#9bd94a', 16.3], ['#f08a5d', 22]] as [c, y]}<line x1="34" y1={y} x2="43" y2={y} style="stroke: {c}" class="w" />{/each}
    <path d="M34,2 L12,9 V19 L34,26 Z" class="b" /><line x1="1" y1="14" x2="12" y2="14" class="o" />
  {:else if kind === 'optical_spectrum_analyzer'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    <path d="M6,21 H9 L10.5,8 L12,21 H17 L18.5,10 L20,21 H25 L26.5,9 L28,21 H33 L34.5,11 L36,21 H38" class="o thin" />
  {:else if kind === 'electrical_spectrum_analyzer'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    <path d="M6,8 C14,8 18,10 22,14 C26,18 30,20 38,20" class="e" /><path d="M6,17 H22 C27,17 30,21 38,22" class="l thin" />
  {:else if kind === 'probe'}
    <line x1="2" y1="10" x2="42" y2="10" class="o" />
    <path d="M22,10 V22 H34" class="o thin" /><rect x="17" y="6" width="10" height="8" rx="1" class="b" />
  {:else if kind === 'pin'}
    <path d="M16,8 h14 l-7,10 z M16,18 h14" class="l" />
    <path d="M4,4 l9,6 M4,10 l9,6" class="o" />
    <line x1="23" y1="18" x2="23" y2="25" class="l" /><line x1="23" y1="3" x2="23" y2="8" class="l" />
  {:else if kind === 'tia'}
    <!-- Feedback resistor from the input node (x 6) to the output node (x 34). -->
    <path d="M6,17 V4 H18 l1.5,-2 l3,4 l3,-4 l3,4 l1.5,-2 H34 V17" class="l thin" />
    <line x1="2" y1="17" x2="10" y2="17" class="l" /><line x1="30" y1="17" x2="42" y2="17" class="l" />
    <path d="M10,9 L30,17 L10,25 Z" class="b" />
    <circle cx="6" cy="17" r="1.3" class="dot" /><circle cx="34" cy="17" r="1.3" class="dot" />
  {:else if kind === 'bessel_thomson'}
    <rect x="4" y="3" width="36" height="22" rx="2" class="b" />
    <path d="M8,10 H20 Q28,10 33,21" class="l" />
  {:else if kind === 'ffe'}
    {#each [4, 17, 30] as x}<rect x={x} y="3" width="10" height="8" rx="1" class="b" />{/each}
    {#each [9, 22, 35] as x}<line x1={x} y1="11" x2={x} y2="19" class="l thin" />{/each}
    <path d="M6,19 H38" class="l" /><text x="22" y="27" class="t">Σ c·x</text>
  {:else if kind === 'receiver_output'}
    <rect x="4" y="3" width="36" height="22" rx="2" class="b" />
    <path d="M9,21 h7 v-5 h7 v-5 h7 v-5 h6" class="l" />
  {:else if kind === 'pam4_analyzer'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    {#each [8, 12.5, 17, 21.5] as y}<line x1="7" y1={y} x2="37" y2={y} class="l thin" />{/each}
    <path d="M7,8 C14,8 16,21.5 22,21.5 S30,8 37,8" class="o thin" />
  {:else if kind === 'eye_diagram'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    <path d="M6,14 C14,4 30,4 38,14 C30,24 14,24 6,14 Z" class="e" />
    <path d="M6,14 C14,24 30,24 38,14 M6,14 C14,4 30,4 38,14" class="e" />
  {:else if kind === 'tdecq'}
    <rect x="3" y="3" width="38" height="22" rx="2" class="b" />
    <path d="M6,14 C12,6 20,6 25,14 C20,22 12,22 6,14 Z" class="e" />
    <text x="33" y="17.5" class="t">dB</text>
  {:else if kind === 'power_meter'}
    <circle cx="22" cy="16" r="10" class="b" />
    <path d="M22,16 L29,9" class="o" /><path d="M14,16 A8,8 0 0 1 30,16" class="l thin" />
  {:else if kind === 'rust_example'}
    <rect x="4" y="3" width="36" height="22" rx="2" class="b" />
    <text x="22" y="17.5" class="t">g·e⁻ʲωτ</text>
  {:else}
    <rect x="6" y="5" width="32" height="18" rx="2" class="b" /><text x="22" y="18" class="t">?</text>
  {/if}
</svg>

<style>
  .sym { width: 44px; height: 28px; flex: none; display: block; }
  .b { fill: #161b28; stroke: #c9d1e0; stroke-width: 1.2; stroke-linejoin: round; }
  .dot { fill: #c9d1e0; }
  .l { fill: none; stroke: #c9d1e0; stroke-width: 1.2; }
  .o { fill: none; stroke: #f08a5d; stroke-width: 1.6; }
  .thin { stroke-width: 0.9; }
  .coil { fill: none; stroke: #f08a5d; stroke-width: 1.4; }
  .e { fill: none; stroke: #6cb6ff; stroke-width: 1.1; }
  .w { stroke-width: 1.3; fill: none; }
  .t { fill: #c9d1e0; font-size: 7px; text-anchor: middle; font-family: system-ui, sans-serif; }
</style>
