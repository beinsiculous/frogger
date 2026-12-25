#!/usr/bin/env python3
"""Author Crosswalk Carnival; running this replaces hand-edited project and patch sources."""
import json
from pathlib import Path

SOURCE = Path(__file__).resolve().parent


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


def note(key, tick, duration=90, velocity=96):
    return dict(pitch=key, start_tick=tick, duration_ticks=duration, velocity=velocity)


def osc(waveform, frequency=440.0, amplitude=1.0, detune_cents=0.0):
    return dict(
        waveform=waveform,
        start_frequency_hz=frequency,
        end_frequency_hz=frequency,
        amplitude=amplitude,
        detune_cents=detune_cents,
    )


def env(attack, decay, sustain, release=0.05):
    return dict(
        attack_seconds=attack,
        decay_seconds=decay,
        sustain_level=sustain,
        release_seconds=release,
    )


def low_pass(cutoff_hz, envelope_amount, resonance, stages=4, key_tracking_ratio=0.6):
    return dict(
        mode='low_pass',
        cutoff_hz=cutoff_hz,
        envelope_amount=envelope_amount,
        resonance=resonance,
        stages=stages,
        key_tracking=True,
        key_tracking_ratio=key_tracking_ratio,
    )


def synth_patch(name, seed, gain, envelope, **extra):
    patch = dict(
        name=name,
        sample_rate=32000,
        seed=seed,
        gain=gain,
        duration_seconds=1.0,
        pitch_tracking=True,
        envelope=envelope,
    )
    patch.update(extra)
    return patch


def main():
    # Original NanoStudio-derived synthesis specs: keep exact MIDI programs, keys, and timings.
    patch_specs = [
        (
            'offbeat_bass',
            58,
            synth_patch(
                'offbeat_bass',
                11600,
                0.26,
                env(0.002, 0.16, 0.10),
                oscillator_mode='mix',
                oscillators=[osc('saw', 440.0, 1.0)],
                filter=low_pass(1150.0, 1.5, 0.50, stages=4, key_tracking_ratio=0.85),
                filter_envelope=env(0.002, 0.15, 0.12),
                waveshaper=dict(drive=2.1, contour=0.0, level=0.60),
            ),
        ),
        (
            'carnival_lead',
            0,
            synth_patch(
                'carnival_lead',
                11601,
                0.20,
                env(0.002, 0.17, 0.15),
                oscillator_mode='sync',
                oscillators=[osc('saw', 440.0, 0.86, detune_cents=4.0)],
                sync=dict(ratio=1.95, modulation_octaves=True, dc_block_hz=15.0),
                filter=low_pass(2600.0, 1.25, 0.34, stages=2, key_tracking_ratio=0.55),
                lfo=dict(
                    rate_hz=6.0,
                    destination='pitch',
                    waveform='sine',
                    depth_cents=15.0,
                ),
            ),
        ),
        (
            'ska_chord',
            1,
            synth_patch(
                'ska_chord',
                11602,
                0.15,
                env(0.001, 0.08, 0.0),
                oscillator_mode='mix',
                oscillators=[
                    osc('pulse30', 440.0, 0.68, detune_cents=-6.0),
                    osc('saw_odd', 440.0, 0.56, detune_cents=6.0),
                ],
                filter=low_pass(2400.0, 1.4, 0.26, stages=4, key_tracking_ratio=0.5),
            ),
        ),
        (
            'round_hop',
            56,
            synth_patch(
                'round_hop',
                11606,
                0.85,
                env(0.002, 0.19, 0.22),
                oscillator_mode='mix',
                oscillators=[
                    osc('triangle', 440.0, 0.76),
                    osc('fm_crystal', 440.0, 0.46, detune_cents=5.0),
                ],
                filter=low_pass(3000.0, 1.35, 0.30, stages=4, key_tracking_ratio=0.6),
                aux_envelope=dict(
                    envelope=env(0.006, 0.08, 0.0),
                    pitch_depth_cents=260.0,
                ),
            ),
        ),
        (
            'tall_hop',
            72,
            synth_patch(
                'tall_hop',
                11607,
                0.95,
                env(0.002, 0.13, 0.0),
                oscillator_mode='ring2',
                oscillators=[
                    osc('sine3', 440.0, 0.84, detune_cents=1200.0),
                    osc('square_triangle', 440.0, 0.78, detune_cents=700.0),
                ],
                filter=low_pass(3200.0, 1.5, 0.38, stages=4, key_tracking_ratio=0.7),
                aux_envelope=dict(
                    envelope=env(0.008, 0.09, 0.0),
                    pitch_depth_cents=380.0,
                ),
                waveshaper=dict(drive=2.2, contour=0.0, level=0.88),
            ),
        ),
        (
            'coop_crash',
            57,
            synth_patch(
                'coop_crash',
                11608,
                0.78,
                env(0.002, 0.25, 0.08),
                oscillator_mode='ring',
                oscillators=[
                    osc('square_triangle', 220.0, 0.88, detune_cents=700.0),
                    osc('saw_odd', 220.0, 0.84),
                ],
                filter=low_pass(1550.0, 1.7, 0.44, stages=4, key_tracking_ratio=0.6),
                aux_envelope=dict(
                    envelope=env(0.008, 0.22, 0.0),
                    pitch_depth_cents=-520.0,
                ),
                lfo=dict(
                    rate_hz=11.0,
                    destination='pitch',
                    waveform='sine',
                    depth_cents=95.0,
                ),
                waveshaper=dict(drive=2.0, contour=0.0, level=0.74),
            ),
        ),
        (
            'carnival_tom',
            47,
            synth_patch(
                'carnival_tom',
                11609,
                0.30,
                env(0.001, 0.13, 0.0),
                oscillator_mode='mix',
                oscillators=[
                    osc('sine', 440.0, 0.90),
                    osc('triangle', 440.0, 0.35),
                ],
                filter=low_pass(1400.0, 1.2, 0.22, stages=2, key_tracking_ratio=0.5),
                aux_envelope=dict(
                    envelope=env(0.001, 0.09, 0.0),
                    pitch_depth_cents=-480.0,
                ),
            ),
        ),
    ]

    for name, _, patch in patch_specs:
        save(SOURCE / 'patches' / f'{name}.json', patch)

    drum_specs = {
        'crosswalk_kick': ('maxwell', 36, 0.72, 0.08, 0.12),
        'crosswalk_snare': ('chiptune', 37, 0.50, 0.07, 0.11),
        'swing_hat': ('chiptune', 40, 0.24, 0.04, 0.05),
    }

    specifications = [
        ('offbeat_bass', 58, True),
        ('carnival_lead', 0, True),
        ('ska_chord', 1, True),
        ('crosswalk_kick', 0, False),
        ('crosswalk_snare', 0, False),
        ('swing_hat', 0, False),
        ('round_hop', 56, True),
        ('tall_hop', 72, True),
        ('coop_crash', 57, True),
        ('carnival_tom', 47, True),
    ]
    instruments = []
    for name, program, pitched in specifications:
        if pitched:
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='synth', patch=f'patches/{name}.json'),
                    midi_program=program,
                    gain=1.0,
                    pan=0.0,
                )
            )
        else:
            kit_name, base_note, gain, _, _ = drum_specs[name]
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='drum_kit', kit=kit_name, base_note=base_note),
                    midi_program=program,
                    gain=gain,
                    pan=0.0,
                )
            )

    tracks=[dict(name=name,instrument=instrument,notes=[]) for name,instrument in
            [('Bounce',0),('Crosswalk',1),('Upstroke',2),('Kick',3),('Snare',4),('Hat',5),('Tom',9),
             ('galop',6),('squawk',8),('fanfare',6),('cadence',6),('jam',7)]]
    # Long-short swung pairs and descending calls answer across two-beat bars.
    hooks=[
        [(0,74,200),(320,71,100),(480,67,280),(800,71,120)],
        [(0,76,280),(320,74,120),(640,71,240)],
        [(0,79,280),(320,76,120),(480,74,120),(800,71,120)],
        [(0,67,120),(320,71,100),(480,74,360)],
        [(0,83,280),(320,79,100),(480,76,280),(800,74,120)],
        [(160,79,240),(480,83,120),(800,86,120)],
        [(0,88,280),(320,86,120),(640,83,240)],
        [(0,79,120),(320,76,100),(480,71,360)],
    ]
    for bar in range(32):
        start=bar*960
        reduced=16<=bar<24
        for offset,key,length in [(0,43,100),(320,50,110),(480,47,100),(800,52,110)]:
            if not reduced or offset in (0,800):
                tracks[0]['notes'].append(note(key,start+offset,length,108 if offset==0 else 92))
        if not reduced or bar%2==0:
            for offset,key,length in hooks[bar%4+(4 if 8<=bar<16 else 0)]:
                tracks[1]['notes'].append(note(key,start+offset,length,90 if bar>=24 else 80))
        for offset in ([800] if reduced else [320,800]):
            for key in ([55,59,62] if bar%2==0 else [55,62,64]):
                tracks[2]['notes'].append(note(key,start+offset,100,75))
        for offset in ([0] if reduced else [0,640]):
            tracks[3]['notes'].append(note(36,start+offset,85,118 if offset==0 else 85))
        tracks[4]['notes'].append(note(38,start+480,80,113))
        for offset in ([320,800] if reduced else [0,320,480,800]):
            tracks[5]['notes'].append(note(42,start+offset,35,76 if offset in (320,800) else 45))
        if bar%8==7:
            for offset,key in [(600,50),(720,47),(840,43)]:
                tracks[6]['notes'].append(note(key,start+offset,70,95))
            tracks[4]['notes'].append(note(38,start+900,40,90))
    tracks[0]['notes'].append(note(43,30600,120,112))
    for index,key in enumerate([74,71,67,76,74,71,79,67]):
        tracks[7]['notes'].append(note(key,index*240,70,82))
    for key in [43,50]:
        tracks[8]['notes'].append(note(key,0,360,116))
    for key in [79,83,86]:
        tracks[9]['notes'].append(note(key,0,360,120))
    for key in [79,83,86,88]:
        tracks[10]['notes'].append(note(key,0,480,124))
    for index,key in enumerate([71,76,74,79]):
        tracks[11]['notes'].append(note(key,index*240,100,95))
    project=dict(format='midi-evil-project',version=2,name='Crosswalk Carnival',tempo_bpm=152,
                 beats_per_bar=2,beat_unit=4,ticks_per_quarter=480,sample_rate=32000,
                 master_gain=0.8,instruments=instruments,tracks=tracks)
    (SOURCE/'crosswalk_carnival.evil').write_text(json.dumps(project,separators=(',',':'))+'\n')
    presets,renders=[],[]
    for index,(name,program,pitched) in enumerate(specifications):
        keys={entry['pitch'] for track in tracks if track['instrument']==index for entry in track['notes']}
        if name=='tall_hop':
            keys.update(entry['pitch'] for entry in tracks[7]['notes'])
        zones=[]
        for key in sorted(keys):
            filename=f'rendered/{name}_{key}.wav'
            renders.append(dict(instrument=index,key=key,ticks=720,wav=filename))
            if pitched:
                longest_note_seconds = 0.40
                release_seconds = 0.05
            else:
                _, _, _, longest_note_seconds, release_seconds = drum_specs[name]
            zones.append(dict(wav=filename,keys=[key,key],root=key,
                              release_seconds=release_seconds,
                              longest_note_seconds=longest_note_seconds))
        if pitched:
            presets.append(dict(name=name,bank=0,program=program,zones=zones))
        else:
            percussion=next((preset for preset in presets if preset['bank']==128),None)
            if percussion is None:
                percussion=dict(name='Crosswalk drums',bank=128,program=0,zones=[])
                presets.append(percussion)
            percussion['zones'].extend(zones)
    save(SOURCE/'bank.json',dict(version=1,name='Crosswalk Carnival',copyright='Original AI synthesis; Be Insiculous; CC0-1.0',presets=presets))
    save(SOURCE/'render.json',dict(seed=11600,sample_rate=32000,velocity=127,gain=0.8,
                                  backing_pitch_classes=[2,4,7,11],cue_pitch_classes=[2,4,7,11],renders=renders))


if __name__=='__main__':
    main()
