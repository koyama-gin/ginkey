"""Platform-independent spring bounce keyframes and true circular-arc rounded-keycap geometry."""
from __future__ import annotations

import math
from typing import List, Tuple

# Press state: (y_offset_px=2.2, inset_px=1.4)
# Release keyframes: crisp natural spring-back with slight upward overshoot then settle
SPRING_RELEASE_FRAMES: List[Tuple[float, float]] = [
    (1.0, 0.7),
    (-1.4, -0.3),   # Natural upward overshoot
    (-0.5, -0.1),
    (0.3, 0.1),     # Subtle settle dip
    (0.0, 0.0),     # Rest
]


def rounded_rect_points(x1: float, y1: float, x2: float, y2: float, r: float, segments: int = 5) -> List[float]:
    """Generate crisp circular-arc polygon points (use with Canvas smooth=False)."""
    r = max(2.0, min(r, (x2 - x1) / 2.0, (y2 - y1) / 2.0))
    pts: List[float] = []
    corners = [
        (x2 - r, y1 + r, -math.pi / 2, 0.0),          # Top-right
        (x2 - r, y2 - r, 0.0, math.pi / 2),           # Bottom-right
        (x1 + r, y2 - r, math.pi / 2, math.pi),       # Bottom-left
        (x1 + r, y1 + r, math.pi, 3 * math.pi / 2),   # Top-left
    ]
    for cx, cy, a0, a1 in corners:
        for i in range(segments + 1):
            ang = a0 + (a1 - a0) * (i / segments)
            pts.append(cx + r * math.cos(ang))
            pts.append(cy + r * math.sin(ang))
    return pts
