/** A value that chases its target. It is still when both are close and nothing moves. */
export class Spring {
  velocity = 0
  target: number

  constructor(
    public value: number,
    private stiffness = 170,
    private damping = 14,
  ) {
    this.target = value
  }

  step(seconds: number) {
    this.velocity += ((this.target - this.value) * this.stiffness - this.velocity * this.damping) * seconds
    this.value += this.velocity * seconds
  }

  get still() {
    return Math.abs(this.velocity) < 0.002 && Math.abs(this.target - this.value) < 0.0005
  }

  rest(value: number) {
    this.value = this.target = value
    this.velocity = 0
  }
}
