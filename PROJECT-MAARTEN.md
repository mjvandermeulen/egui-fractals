# Animation no rotation:

# Follow the path

- Path[0,1,0,2]

The animation elapsed: animation.ln_scale.

PathStep struct:

- step_ln_scale // total "time" this step takes.
- step_scale
- step_rotation
- step_translation?

Then
PathSteps[] steps.get(n).or_else(|| v.last()) see Claude.

PathSteps {

- steps: Pathsteps,
- ~elapsed_steps, usize~

phase: f32. // Truly helpfull now.

<!-- needed? -->

repeated_cycles: Option(usize) // How many complete steps have been repeated

}

# Koch zoom in:

Steps:

- make an OK Koch.
- pick a branch; (say 3 2 1)
- pick a target branch
- animate

# Bugs:

- [x] the thick "squares" fractal disappear too soon in animation, because the culling is happening too soon.
- [ ] when the generator line is bigger -> cycle scale is negative -> compare scale with loop scale goes the wrong way.

# wording:

“The spiral similarity centered at O sends A to B” (the most common phrasing) (Claude)

# NOTE:

# RAYON

~~no improvements found. Only kept for benching...~~
removed, since no improvement found: reason: long Shapes Vecs?

# TODO

## NOW

- [ ] make pointer disappear during dragging.
- [ ] custom zoom center:
    - [ ] Change from global to local coords.
    - [ ] store outside of the enum, so it can be used again after switching back to custom.
- [ ] change segment back to line, to avoid confusiong with standard egui terminoly. (in egui a line is a segment....)
- [ ] check if looking for nearest line, compares length_sq()!
- [x] Add Pause Animation (MOVING ALL PAINT CODE INTO ANIMATION FOR NOW.
- [?] FIX wrong name for paint_fractal (currently "animate")
- [x] Set speed in "2x zoom per minute" (currently seconds/cycles)
- [ ] UI change of `animation_repetition_cycle` => "repeat when showing" (Tool tip: percentage of length showing when repetition can start)
- [x] FIX: animation rainbow.
- [x] Replace Line animation: Don't fade
- [x] **FIX REPLACE LINE!**
- [ ] **Reset depth when you make a change. :). Default to yes.**

### Animation quick now

## This mermaid is outdated.

Make this mermaid work again: Now multiple functions when animating. (functional programming ish ish ish)

```mermaid
graph TD
    Design[Design OUTDATED MERMAID DIAGRAM] -->|self.design_lines| ToGlobalVecs[to global design vecs]
    ToGlobalVecs -->|global design vectors| DO{Design Only?}
    DO --> |yes| PaintDesign[Paint Design]
    DO --> |no| AniChoice{animation?}
    AniChoice --> |yes|AF
    AniChoice --> |no|Paint[Paint]
    AF[Animation Frame] --> |blueprint_vectors|Paint[Paint]
```

- [ ] add animation length slider
- [x] always have a default animation: no Option needed!

### Animation bigger tasks and ideas

- [ ] Issue: Currently, when selecting a zoom center, the animation is ignored, as if the design is showing. We may need 3 coordinate systems, but prob not.
    - [ ] local (design)
    - [ ] global static (non animated paint coords)
    - [ ] animation (e.g.: When I select the start of branch 0,0,0 (grandchild of the first generator by following the first generator transformation), it should pick the start of the design line, no matter if animating or not.)
- [ ] KOCH
- [ ] Grow the branchs vs more opaque: only draw first .phase part of the branch. (direction???)
- [ ] Snap points / lengths to
    - [ ] grid
    - [ ] base line
    - [ ] fixed fraction length (e.g. : 1/3 of baseline)

## FIX

- [ ] use "initiator" and "generator"

## NOTE

- [ ] I have changed the naming to vec and rot (~~dir vs rot: dir is absolute. rot is relative.~~)
- [ ] vec and **rot** CAN INCLUDE SCALING!
    - [ ] It's cleaner to use a non scaling rotation _and_ scaling. (UI design: use this strategy)
    - [ ] To only do a simple matrix multiplication (Computation critical): Use only a Rot2

## LATER

- [x] reset Zoom button
- [ ] fractals. START ALL WITH ONLY DEPTH = 1. NO SPOILER
    - [ ] twig
    - [ ] tree
    - [ ] leaf (not mirrored, 2 branches)
    - [ ] snowflake
    - [ ] squares
- [x] ?DONE? on free/tree/loop switch: update design_lines
- [x] fine tune:
    - [x] Alt: 10 times
    - [x] Ctrl: 100 times
- [ ] hover to select line, then drag or flip that line
- [x] add branches by drawing
- [ ] show design line count
- [ ] offer to delete the shortest design line
- [ ] criterion bench: regroup?

## MUCH LATER

- [ ] show design params in ui and allow to manually set the numbers.

# THOUGHTS

- the width of the line is independent of the screen size!
- for the crucial fast shape painting: Are we using Rot2 to scale and rotate? (In the transformations)

# Design

keys:

- up down: level
- 0..8: depth level
- 9: deepest level

- press and hold d (or SHIFT-D to toggle): Show design
- alt 10x fine tune
- ctrl: 100x fine tune

- two finger scroll
- pinch zoom

# Structs and such:

## Node

_Oct 2026: I'm confused about this wording. Node was used in the original clock fractal for what's now called a Branch. Here it's a "View"._

A Node is like the new view you create on a phone when you stretch, rotate and move an image on a phone with two fingers. It's defined by a position and a vector.

Zoom: ===> Node, Zoom is the top zoom in the settings...

- position
- vector
- line_width

## Transformation

- Translation
- Rotation (includes scaling)

# Thoughts

## width of line

~~The vector length determines the thickness of the line. maybe....~~ Not the case now, but I'd like it.

What if you start the first gen branches with thickness 1?

# FIX HANGING ON START:

```

cd /Users/mjvandermeulen/Library/Application Support/egui-demo-app
ls
app.ron

```

remove the app.ron file.
