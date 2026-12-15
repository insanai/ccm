import Std

namespace GitAnalysis

variable {Path Entry Context : Type}

/-- Outside the candidate set both the raw entry and the selection context agree. -/
theorem candidate_complete {raw₀ raw₁ : Path → Entry} {ctx₀ ctx₁ : Path → Context}
    (select : Path → Entry → Context → Option Entry) (candidate : Path → Prop)
    (cover : ∀ p, ¬ candidate p → raw₀ p = raw₁ p ∧ ctx₀ p = ctx₁ p)
    (p : Path) (changed : select p (raw₀ p) (ctx₀ p) ≠ select p (raw₁ p) (ctx₁ p)) :
    candidate p := by
  apply Classical.byContradiction
  intro outside
  obtain ⟨hr, hc⟩ := cover p outside
  exact changed (by rw [hr, hc])

inductive Impact (seed : Path → Prop) (step : Path → Path → Prop) : Path → Prop where
  | root {x} : seed x → Impact seed step x
  | next {x y} : Impact seed step x → step x y → Impact seed step y

theorem least (seed : Path → Prop) (step : Path → Path → Prop) (closed : Path → Prop)
    (base : ∀ x, seed x → closed x)
    (extend : ∀ x y, closed x → step x y → closed y)
    {x} (h : Impact seed step x) : closed x := by
  induction h with
  | root hs => exact base _ hs
  | next _ edge ih => exact extend _ _ ih edge

inductive Source where
  | declared
  | suggested
  deriving DecidableEq

def eligible (rows : List (Source × Path × Path)) (x y : Path) : Prop :=
  (Source.declared, x, y) ∈ rows

/-- A mixed report may append any number of suggestions. -/
theorem advisory_invariance (seed : Path → Prop) (rows : List (Source × Path × Path))
    (extra : List (Path × Path)) (x : Path) :
    Impact seed (eligible (rows ++ extra.map (fun e => (Source.suggested, e)))) x ↔
      Impact seed (eligible rows) x := by
  have same : eligible (rows ++ extra.map (fun e => (Source.suggested, e))) = eligible rows := by
    funext a b
    simp [eligible]
  rw [same]

def hits (f : Entry → Bool) (xs : List Entry) := (xs.filter f).length

theorem support_bound (a b : Entry → Bool) (xs : List Entry) :
    hits (fun x => a x && b x) xs ≤ hits a xs := by
  induction xs with
  | nil => exact Nat.le_refl 0
  | cons x xs ih =>
    unfold hits at *
    cases ha : a x <;> cases hb : b x <;> simp [ha, hb] <;> omega

end GitAnalysis
