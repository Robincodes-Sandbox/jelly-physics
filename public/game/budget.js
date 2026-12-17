// Leave room for debris even when the hose has reached its limit.
export const capacity=65536;
export const canPour=count=>count<capacity-16384;
