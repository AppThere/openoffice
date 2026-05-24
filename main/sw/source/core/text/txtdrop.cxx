/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


#include <hintids.hxx>
#include <vcl/metric.hxx>
#include <vcl/window.hxx>
#include <vcl/svapp.hxx>
#include <paratr.hxx>
#include <txtfrm.hxx>	// Format()
#include <charfmt.hxx>
#include <viewopt.hxx>	// SwViewOption
#include <viewsh.hxx>	// ViewShell
#include <pordrop.hxx>
#include <itrform2.hxx>
#include <txtpaint.hxx>	// SwSaveClip
#include <blink.hxx>	// pBlink
#include <breakit.hxx>
#include <com/sun/star/i18n/ScriptType.hdl>
#include <com/sun/star/i18n/WordType.hpp>
#include <editeng/langitem.hxx>
#include <charatr.hxx>
#include <editeng/fhgtitem.hxx>
#include <switerator.hxx>

using namespace ::com::sun::star::i18n;
using namespace ::com::sun::star;

/*************************************************************************
 * lcl_IsDropFlyInter
 *
 * Calculates if a drop caps portion intersects with a fly
 * The width and height of the drop caps portion are passed as arguments,
 * the position is calculated from the values in rInf
 *************************************************************************/

sal_Bool lcl_IsDropFlyInter( const SwTxtFormatInfo &rInf,
							 sal_uInt16 nWidth, sal_uInt16 nHeight )
{
	const SwTxtFly *pTxtFly = rInf.GetTxtFly();
	if( pTxtFly && pTxtFly->IsOn() )
	{
		SwRect aRect( rInf.GetTxtFrm()->Frm().Pos(), Size( nWidth, nHeight) );
		aRect.Pos() += rInf.GetTxtFrm()->Prt().Pos();
		aRect.Pos().X() += rInf.X();
		aRect.Pos().Y() = rInf.Y();
		aRect = pTxtFly->GetFrm( aRect );
		return aRect.HasArea();
	}

	return sal_False;
}

/*************************************************************************
 * class SwDropSave
 *************************************************************************/


/*************************************************************************
 * SwDropPortionPart DTor
 *************************************************************************/

SwDropPortionPart::~SwDropPortionPart()
{
	if ( pFollow )
		delete pFollow;
	delete pFnt;
}

/*************************************************************************
 * SwDropPortion CTor, DTor
 *************************************************************************/

SwDropPortion::SwDropPortion( const MSHORT nLineCnt,
							  const KSHORT nDrpHeight,
							  const KSHORT nDrpDescent,
							  const KSHORT nDist )
  : pPart( 0 ),
	nLines( nLineCnt ),
	nDropHeight(nDrpHeight),
	nDropDescent(nDrpDescent),
	nDistance(nDist),
	nFix(0),
	nX(0)
{
	SetWhichPor( POR_DROP );
}

SwDropPortion::~SwDropPortion()
{
	delete pPart;
	if( pBlink )
		pBlink->Delete( this );
}

sal_Bool SwTxtSizeInfo::_HasHint( const SwTxtNode* pTxtNode, xub_StrLen nPos )
{
	return 0 != pTxtNode->GetTxtAttrForCharAt(nPos);
}

/*************************************************************************
 * SwTxtNode::GetDropLen()
 *
 * nWishLen = 0 indicates that we want a whole word
 *************************************************************************/


/*************************************************************************
 * SwTxtNode::GetDropSize()
 *
 * If a dropcap is found the return value is true otherwise false. The
 * drop cap sizes passed back by reference are font height, drop height
 * and drop descent.
 *************************************************************************/
bool SwTxtNode::GetDropSize(int& rFontHeight, int& rDropHeight, int& rDropDescent) const
{
	rFontHeight = 0;
	rDropHeight = 0;

	// get text frame
	SwIterator<SwTxtFrm,SwTxtNode> aIter( *this );
	for( SwTxtFrm* pLastFrm = aIter.First(); pLastFrm; pLastFrm = aIter.Next() )
	{
	}

	if (rFontHeight==0 && rDropHeight==0 && rDropDescent==0)
	{
		const sal_uInt16 nLines = rDrop.GetLines();

		const SvxFontHeightItem& rItem = (SvxFontHeightItem&)rSet.Get( RES_CHRATR_FONTSIZE );
		rFontHeight = rItem.GetHeight();
		rDropHeight = nLines * rFontHeight;
		rDropDescent = rFontHeight / 5;
		return false;
	}

	return true;
}

/*************************************************************************
 * SwDropPortion::PaintTxt()
 *************************************************************************/

// Die Breite manipulieren, sonst werden die Buchstaben gestretcht

void SwDropPortion::PaintTxt( const SwTxtPaintInfo &rInf ) const
{
	if ( rInf.OnWin() &&
		 !rInf.GetOpt().IsPagePreview() && !rInf.GetOpt().IsReadonly() && SwViewOption::IsFieldShadings() )
		 rInf.DrawBackground( *this );

	ASSERT( nDropHeight && pPart && nLines != 1, "Drop Portion painted twice" );

	const SwDropPortionPart* pCurrPart = GetPart();
	const xub_StrLen nOldLen = GetLen();

	const SwTwips nBasePosY = rInf.Y();
	((SwTxtPaintInfo&)rInf).Y( nBasePosY + nY );
	SwDropSave aSave( rInf );
	// for text inside drop portions we let vcl handle the text directions
	SwLayoutModeModifier aLayoutModeModifier( *rInf.GetOut() );
	aLayoutModeModifier.SetAuto();

	while ( pCurrPart )
	{
		((SwDropPortion*)this)->SetLen( pCurrPart->GetLen() );
		((SwTxtPaintInfo&)rInf).SetLen( pCurrPart->GetLen() );
		SwFontSave aFontSave( rInf, &pCurrPart->GetFont() );

		SwTxtPortion::Paint( rInf );

		((SwTxtPaintInfo&)rInf).SetIdx( rInf.GetIdx() + pCurrPart->GetLen() );
		((SwTxtPaintInfo&)rInf).X( rInf.X() + pCurrPart->GetWidth() );
		pCurrPart = pCurrPart->GetFollow();
	}

	((SwTxtPaintInfo&)rInf).Y( nBasePosY );
	((SwDropPortion*)this)->SetLen( nOldLen );
}

/*************************************************************************
 * SwDropPortion::Paint()
 *************************************************************************/

void SwDropPortion::PaintDrop( const SwTxtPaintInfo &rInf ) const
{
	// ganz normale Ausgabe wird w?hrend des normalen Paints erledigt
	if( ! nDropHeight || ! pPart || nLines == 1 )
		return;

	// Luegenwerte einstellen!
	const KSHORT nOldHeight = Height();
	const KSHORT nOldWidth = Width();
	const KSHORT nOldAscent = GetAscent();
	const SwTwips nOldPosY = rInf.Y();
	const KSHORT nOldPosX = (KSHORT)rInf.X();
	const SwParaPortion *pPara = rInf.GetParaPortion();
	const Point aOutPos( nOldPosX + nX, nOldPosY - pPara->GetAscent()
						 - pPara->GetRealHeight() + pPara->Height() );
	// Retusche nachholen.

	// Set baseline
	((SwTxtPaintInfo&)rInf).Y( aOutPos.Y() + nDropHeight );

	// for background
	((SwDropPortion*)this)->Height( nDropHeight + nDropDescent );
	((SwDropPortion*)this)->Width( Width() - nX );
	((SwDropPortion*)this)->SetAscent( nDropHeight );

	// Clipregion auf uns einstellen!
	// Und zwar immer, und nie mit dem bestehenden ClipRect
	// verrechnen, weil dies auf die Zeile eingestellt sein koennte.

	SwRect aClipRect;
	if ( rInf.OnWin() )
	{
		aClipRect = SwRect( aOutPos, SvLSize() );
		aClipRect.Intersection( rInf.GetPaintRect() );
	}
	SwSaveClip aClip( (OutputDevice*)rInf.GetOut() );
	aClip.ChgClip( aClipRect, rInf.GetTxtFrm() );
	// Das machen, was man sonst nur macht ...
	PaintTxt( rInf );

	// Alte Werte sichern
	((SwDropPortion*)this)->Height( nOldHeight );
	((SwDropPortion*)this)->Width( nOldWidth );
	((SwDropPortion*)this)->SetAscent( nOldAscent );
	((SwTxtPaintInfo&)rInf).Y( nOldPosY );
}

/*************************************************************************
 * virtual SwDropPortion::Paint()
 *************************************************************************/

void SwDropPortion::Paint( const SwTxtPaintInfo &rInf ) const
{
	// ganz normale Ausgabe wird hier erledigt.
	if( ! nDropHeight || ! pPart || 1 == nLines )
	{
		if ( rInf.OnWin() &&
			 !rInf.GetOpt().IsPagePreview() && !rInf.GetOpt().IsReadonly() && SwViewOption::IsFieldShadings() )
			 rInf.DrawBackground( *this );

		// make sure that font is not rotated
		SwFont* pTmpFont = 0;
		if ( rInf.GetFont()->GetOrientation( rInf.GetTxtFrm()->IsVertical() ) )
		{
			pTmpFont = new SwFont( *rInf.GetFont() );
			pTmpFont->SetVertical( 0, rInf.GetTxtFrm()->IsVertical() );
		}

		SwFontSave aFontSave( rInf, pTmpFont );
		// for text inside drop portions we let vcl handle the text directions
		SwLayoutModeModifier aLayoutModeModifier( *rInf.GetOut() );
		aLayoutModeModifier.SetAuto();

		SwTxtPortion::Paint( rInf );
		delete pTmpFont;
	}
}

/*************************************************************************
 * virtual Format()
 *************************************************************************/


sal_Bool SwDropPortion::FormatTxt( SwTxtFormatInfo &rInf )
{
	const xub_StrLen nOldLen = GetLen();
	const xub_StrLen nOldInfLen = rInf.GetLen();
	const sal_Bool bFull = SwTxtPortion::Format( rInf );
	if( bFull )
	{
		// sieht zwar nicht gut aus, aber was soll man schon machen?
		rInf.SetUnderFlow( 0 );
		Truncate();
		SetLen( nOldLen );
		rInf.SetLen( nOldInfLen );
	}
	return bFull;
}

/*************************************************************************
 * virtual GetTxtSize()
 *************************************************************************/



/*************************************************************************
 * virtual GetCrsrOfst()
 *************************************************************************/

xub_StrLen SwDropPortion::GetCrsrOfst( const KSHORT ) const
{
	return 0;
}

/*************************************************************************
 * SwTxtFormatter::CalcDropHeight()
 *************************************************************************/

void SwTxtFormatter::CalcDropHeight( const MSHORT nLines )
{
	const SwLinePortion *const pOldCurr = GetCurr();
	KSHORT nDropHght = 0;
	KSHORT nAscent = 0;
	KSHORT nHeight = 0;
	KSHORT nDropLns = 0;
	sal_Bool bRegisterOld = IsRegisterOn();
	bRegisterOn = sal_False;

	Top();

	while( GetCurr()->IsDummy() )
	{
		if ( !Next() )
			break;
	}

	// Wenn wir nur eine Zeile haben returnen wir 0
	if( GetNext() || GetDropLines() == 1 )
	{
		for( ; nDropLns < nLines; nDropLns++ )
		{
			if ( GetCurr()->IsDummy() )
				break;
			else
			{
				CalcAscentAndHeight( nAscent, nHeight );
				nDropHght = nDropHght + nHeight;
				bRegisterOn = bRegisterOld;
			}
			if ( !Next() )
			{
				nDropLns++; // Fix: 11356
				break;
			}
		}

		// In der letzten Zeile plumpsen wir auf den Zeilenascent!
		nDropHght = nDropHght - nHeight;
		nDropHght = nDropHght + nAscent;
		Top();
	}
}

/*************************************************************************
 * SwTxtFormatter::GuessDropHeight()
 *
 * Wir schaetzen mal, dass die Fonthoehe sich nicht aendert und dass
 * erst mindestens soviele Zeilen gibt, wie die DropCap-Einstellung angibt.
 *
 *************************************************************************/



void SwTxtFormatter::GuessDropHeight( const MSHORT nLines )
{
	ASSERT( nLines, "GuessDropHeight: Give me more Lines!" );
	KSHORT nAscent = 0;
	KSHORT nHeight = 0;
	SetDropDescent( nHeight - nAscent );
	SetDropHeight( nHeight * nLines - GetDropDescent() );
}

/*************************************************************************
 * SwTxtFormatter::NewDropPortion
 *************************************************************************/


/*************************************************************************
 * SwTxtPainter::PaintDropPortion()
 *************************************************************************/



void SwTxtPainter::PaintDropPortion()
{
	const SwDropPortion *pDrop = GetInfo().GetParaPortion()->FindDropPortion();
	ASSERT( pDrop, "DrapCop-Portion not available." );
	if( !pDrop )
		return;

	const SwTwips nOldY = GetInfo().Y();

	Top();

	GetInfo().SetpSpaceAdd( pCurr->GetpLLSpaceAdd() );
	GetInfo().ResetSpaceIdx();
	GetInfo().SetKanaComp( pCurr->GetpKanaComp() );
	GetInfo().ResetKanaIdx();

	// 8047: Drops und Dummies
	while( !pCurr->GetLen() && Next() )
		;

	// MarginPortion und Adjustment!
	const SwLinePortion *pPor = pCurr->GetFirstPortion();
	KSHORT nX = 0;
	while( pPor && !pPor->IsDropPortion() )
	{
		nX = nX + pPor->Width();
		pPor = pPor->GetPortion();
	}
	Point aLineOrigin( GetTopLeft() );

#ifdef NIE
	// Retusche nachholen...
	if( nX )
	{
		const Point aPoint( Left(), Y() );
		const Size aSize( nX - 1, GetDropHeight()+GetDropDescent() );
		SwRect aRetouche( aPoint, aSize );
		GetInfo().DrawRect( aRetouche );
	}
#endif

	aLineOrigin.X() += nX;
	KSHORT nTmpAscent, nTmpHeight;
	CalcAscentAndHeight( nTmpAscent, nTmpHeight );
	aLineOrigin.Y() += nTmpAscent;
	GetInfo().SetIdx( GetStart() );
	GetInfo().SetPos( aLineOrigin );
	GetInfo().SetLen( pDrop->GetLen() );

	pDrop->PaintDrop( GetInfo() );

	GetInfo().Y( nOldY );
}

/*************************************************************************
 * class SwDropCapCache
 *
 * Da die Berechnung der Fontgroesse der Initialen ein teures Geschaeft ist,
 * wird dies durch einen DropCapCache geschleust.
 *************************************************************************/

#define DROP_CACHE_SIZE 10


/*************************************************************************
 * SwDropCapCache Ctor / Dtor
 *************************************************************************/

SwDropCapCache::SwDropCapCache() : nIndex( 0 )
{
	memset( &aMagicNo, 0, sizeof(aMagicNo) );
	memset( &aWishedHeight, 0, sizeof(aWishedHeight) );
}

void SwDropPortion::DeleteDropCapCache()
{
	delete pDropCapCache;
}


/*************************************************************************
 * virtual Format()
 *************************************************************************/

sal_Bool SwDropPortion::Format( SwTxtFormatInfo &rInf )
{
	sal_Bool bFull = sal_False;
	Fix( (sal_uInt16)rInf.X() );

	SwLayoutModeModifier aLayoutModeModifier( *rInf.GetOut() );
	aLayoutModeModifier.SetAuto();

	if( nDropHeight && pPart && nLines!=1 )
	{
		if( !pDropCapCache )
			pDropCapCache = new SwDropCapCache();

		// adjust font sizes to fit into the rectangle
		pDropCapCache->CalcFontSize( this, rInf );

		const long nOldX = rInf.X();
		{
			SwDropSave aSave( rInf );
			SwDropPortionPart* pCurrPart = pPart;

			while ( pCurrPart )
			{
				rInf.SetLen( pCurrPart->GetLen() );
				SwFont& rFnt = pCurrPart->GetFont();
				{
					SwFontSave aFontSave( rInf, &rFnt );
			// Durch FormatTxt kann nHeight auf 0 gesetzt worden sein
			if ( !Height() )
				Height( rInf.GetTxtHeight() );

			// Jetzt noch einmal der ganze Spass
			nDropHeight = nLines = 0;
			delete pPart;
			pPart = NULL;

			// meanwhile use normal formatting
			bFull = SwTxtPortion::Format( rInf );
		}
		else
			rInf.SetDropInit( sal_True );

		Height( rInf.GetTxtHeight() );
		SetAscent( rInf.GetAscent() );
	}
	else
		bFull = SwTxtPortion::Format( rInf );

	if( bFull )
		nDistance = 0;
	else
	{
		const KSHORT nWant = Width() + GetDistance();
		const KSHORT nRest = (sal_uInt16)(rInf.Width() - rInf.X());
		if( ( nWant > nRest ) ||
			lcl_IsDropFlyInter( rInf, Width() + GetDistance(), nDropHeight ) )
			nDistance = 0;

		Width( Width() + nDistance );
	}
	return bFull;
}

/* vim: set noet sw=4 ts=4: */
