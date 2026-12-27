import { Component, type ReactNode, type RefObject } from "react";
import {
  arriveCards,
  cardPositions,
  moveCards,
  type CardPositions,
} from "../../lib/motion";

interface CardMotionProps {
  list: RefObject<HTMLElement | null>;
  /** Muda quando os cards trocam de lugar: visualização, ordem ou aparelhos. */
  layout: string;
  /**
   * Animações desligadas. Vem por propriedade porque os cards podem surgir na
   * mesma atualização que traz as configurações, antes de `data-motion` mudar.
   */
  still: boolean;
  children: ReactNode;
}

/**
 * Movimento dos cards da Home (REF-070). É uma classe porque só
 * `getSnapshotBeforeUpdate` lê as posições antes de o React mexer no DOM, sem
 * medir nada quando a disposição não muda.
 */
export class CardMotion extends Component<CardMotionProps> {
  private arrived = false;

  override componentDidMount() {
    // No desenvolvimento, o React monta duas vezes.
    if (this.arrived || this.props.still) return;
    this.arrived = true;
    arriveCards(this.props.list.current?.children ?? []);
  }

  override getSnapshotBeforeUpdate(
    previous: CardMotionProps,
  ): CardPositions | null {
    return previous.layout === this.props.layout
      ? null
      : cardPositions(this.props.list.current);
  }

  override componentDidUpdate(
    _props: CardMotionProps,
    _state: unknown,
    before: CardPositions | null,
  ) {
    moveCards(this.props.list.current, before);
  }

  override render() {
    return this.props.children;
  }
}
